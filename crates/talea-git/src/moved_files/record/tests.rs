use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use talea_core::{RepositoryLayout, RepositoryPath};

use super::super::MovedFiles;
use super::super::tests::repository;
use super::{NAME, return_moved_files};

fn folders(root: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(root.join(".git")).unwrap();
    entries.map(|entry| entry.unwrap().path()).collect()
}

/// Sposta `a.txt` e `deep/b.txt`, e si interrompe.
fn interrupted(layout: &RepositoryLayout) {
    let paths = ["a.txt", "deep/b.txt"].map(|name| RepositoryPath::parse(name).unwrap());
    let layout = layout.clone();
    let interrupted = std::thread::spawn(move || {
        let mut moved = MovedFiles::recorded();
        moved.take(&layout, &paths).unwrap();
        moved.remove_empty_folders(layout.root());
        // Finché chi li ha spostati lavora, nessun altro li tocca.
        assert!(return_moved_files(&layout).is_empty());
        assert!(!layout.root().join("a.txt").exists());
        std::panic::resume_unwind(Box::new("closed"));
    });
    interrupted.join().unwrap_err();
}

/// Fuori da Windows un processo che un'altra prova sta avviando tiene prenotato anche questo registro, finché non è
/// partito davvero.
fn return_when_free(layout: &RepositoryLayout, awaited: &Path) {
    let start = Instant::now();
    loop {
        assert!(return_moved_files(layout).is_empty());
        if awaited.exists() || start.elapsed() > Duration::from_secs(5) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn files_go_back_if_who_moved_them_is_gone() {
    let folder = tempfile::tempdir().unwrap();
    let layout = repository(folder.path());
    std::fs::create_dir(folder.path().join("deep")).unwrap();
    let [a, b] = ["a.txt", "deep/b.txt"].map(|name| folder.path().join(name));
    for file in [&a, &b] {
        std::fs::write(file, "mine").unwrap();
    }
    interrupted(&layout);
    assert!(!a.exists() && !b.parent().unwrap().exists());
    return_when_free(&layout, &b);
    for file in [&a, &b] {
        assert_eq!(std::fs::read_to_string(file).unwrap(), "mine");
    }
    assert_eq!(folders(folder.path()).len(), 0);
    // Se al loro posto intanto c'è altro resta quello, e l'altro non si butta. Dopo non se ne parla più.
    interrupted(&layout);
    std::fs::write(&a, "newer").unwrap();
    return_when_free(&layout, &b);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "newer");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "mine");
    let left = folders(folder.path());
    assert_eq!(std::fs::read_to_string(left[0].join("0")).unwrap(), "mine");
    std::fs::remove_file(&a).unwrap();
    assert!(return_moved_files(&layout).is_empty());
    assert!(!a.exists());
}

/// Può averlo scritto l'utente: qualcuno lo deve ritrovare.
#[test]
fn a_file_that_cannot_go_back_is_told() {
    let folder = tempfile::tempdir().unwrap();
    let layout = repository(folder.path());
    let path = RepositoryPath::parse("a.txt").unwrap();
    let file = folder.path().join("a.txt");
    // Al suo posto ce n'è un altro, oppure non doveva più tornare.
    for (is_finished, now) in [(false, Some("new")), (true, Some("new")), (true, None)] {
        std::fs::write(&file, "mine").unwrap();
        let interrupted = {
            let (layout, path, file) = (layout.clone(), path.clone(), file.clone());
            std::thread::spawn(move || {
                let mut moved = MovedFiles::irreplaceable();
                moved.take(&layout, [&path]).unwrap();
                if let Some(now) = now {
                    std::fs::write(file, now).unwrap();
                }
                if is_finished {
                    moved.finish();
                }
                std::panic::resume_unwind(Box::new("closed"));
            })
        };
        interrupted.join().unwrap_err();
        let start = Instant::now();
        let left = loop {
            let left = return_moved_files(&layout);
            if !left.is_empty() || start.elapsed() > Duration::from_secs(5) {
                break left;
            }
        };
        let [left] = left.as_slice() else {
            panic!("{is_finished}, {now:?}: {left:?}");
        };
        assert_eq!(left.path(), &path);
        assert_eq!(std::fs::read_to_string(&file).ok().as_deref(), now);
        let place = folder.path().join("deep/found.txt");
        left.move_to(&place).unwrap();
        assert_eq!(std::fs::read_to_string(&place).unwrap(), "mine");
        assert_eq!(folders(folder.path()).len(), 0);
        // Se ne parla una volta sola.
        assert!(return_moved_files(&layout).is_empty());
        std::fs::remove_file(&place).unwrap();
    }
}

/// `git add` lo prenderebbe per un file nuovo dell'utente.
#[test]
fn a_file_that_was_not_finished_goes_away() {
    let folder = tempfile::tempdir().unwrap();
    let layout = repository(folder.path());
    std::fs::create_dir(folder.path().join("deep")).unwrap();
    for name in ["a.txt", "deep/b.txt"] {
        let path = RepositoryPath::parse(name).unwrap();
        let interrupted = {
            let layout = layout.clone();
            std::thread::spawn(move || {
                let mut moved = MovedFiles::recorded();
                let near = moved.create_beside(&layout, &path).unwrap();
                let near = near.into_temp_path().keep().unwrap();
                assert!(near.exists());
                // Resta la cartella, con il suo registro.
                let place = layout.root().join(path.as_str());
                std::fs::write(&place, "mine").unwrap();
                moved.take(&layout, [&path]).unwrap();
                std::panic::resume_unwind(Box::new("closed"));
            })
        };
        interrupted.join().unwrap_err();
        let place = folder.path().join(name);
        return_when_free(&layout, &place);
        let beside = std::fs::read_dir(place.parent().unwrap()).unwrap();
        let beside = beside.map(|entry| entry.unwrap().file_name());
        let ours = beside.filter(|name| name.to_string_lossy().starts_with(".talea-"));
        assert_eq!(ours.count(), 0, "{name}");
    }
}

/// Un repository scaricato può contenere una cartella con lo stesso nome, preparata da qualcun altro.
#[test]
fn a_forged_record_does_not_lead_elsewhere() {
    let outside = tempfile::tempdir().unwrap();
    let root = outside.path().join("repository");
    std::fs::create_dir(&root).unwrap();
    let layout = repository(&root);
    let forged = root.join(".git/.talea-moved-forged");
    std::fs::create_dir(&forged).unwrap();
    for (now, content) in [("0", "zero"), ("1", "one")] {
        std::fs::write(forged.join(now), content).unwrap();
    }
    std::fs::create_dir(forged.join("2")).unwrap();
    std::fs::write(outside.path().join("secret"), "secret").unwrap();
    let records = [
        ("0", "../escaped"),
        ("../../../secret", "secret"),
        ("2", "folder"),
        ("1", "fine.txt"),
        // Si toglie solo ciò che ha il nome dei file non finiti.
        ("new", "../secret"),
        ("new", "mine.txt"),
    ];
    std::fs::write(root.join("mine.txt"), "mine").unwrap();
    let records = records.map(|(now, path)| format!("{now}\0{path}\0"));
    std::fs::write(forged.join(NAME), records.concat() + "1\0cut").unwrap();
    assert!(return_moved_files(&layout).is_empty());
    let mut names: Vec<_> = std::fs::read_dir(&root).unwrap().collect();
    names.retain(|entry| entry.as_ref().unwrap().file_name() != ".git");
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(root.join("mine.txt").exists());
    assert_eq!(
        std::fs::read_to_string(root.join("fine.txt")).unwrap(),
        "one"
    );
    assert!(!outside.path().join("escaped").exists());
    assert!(outside.path().join("secret").exists());
}
