use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use talea_core::{RepositoryLayout, RepositoryPath};

use super::super::tests::{our_folders, repository};
use super::super::{Folders, Journal, MovedFiles, Returning};
use super::{LeftAside, return_moved_files};

/// Un repository, e fuori i dati di Talea.
struct Place {
    home: tempfile::TempDir,
    layout: RepositoryLayout,
    journal: Journal,
}

impl Place {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("repository");
        std::fs::create_dir(&root).unwrap();
        Self {
            layout: repository(&root),
            journal: Journal::in_folder(&home.path().join("moving")),
            home,
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.layout.root().join(name)
    }

    fn write(&self, name: &str, content: &str) {
        let file = self.file(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content).unwrap();
    }

    fn text(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.file(name)).ok()
    }

    /// Talea si chiude mentre fa `work`.
    fn closing_during(
        &self,
        work: impl FnOnce(&RepositoryLayout, &Journal) -> MovedFiles + Send + 'static,
    ) {
        let (layout, journal) = (self.layout.clone(), self.journal.clone());
        let interrupted = std::thread::spawn(move || {
            let _moved = work(&layout, &journal);
            // Finché chi li ha spostati lavora, nessun altro li tocca.
            assert!(return_moved_files(&layout, &journal).is_empty());
            std::panic::resume_unwind(Box::new("closed"));
        });
        interrupted.join().unwrap_err();
    }

    /// Fuori da Windows un processo che un'altra prova sta avviando tiene prenotato anche questo registro, finché non è
    /// partito davvero.
    fn reopen_until(&self, is_done: impl Fn(&[LeftAside]) -> bool) -> Vec<LeftAside> {
        let start = Instant::now();
        loop {
            let left = return_moved_files(&self.layout, &self.journal);
            if is_done(&left) || start.elapsed() > Duration::from_secs(5) {
                return left;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn records(&self) -> Vec<PathBuf> {
        let entries = std::fs::read_dir(self.home.path().join("moving"));
        let entries = entries.into_iter().flatten();
        entries.map(|entry| entry.unwrap().path()).collect()
    }

    /// Non resta nulla di ciò che serve solo a Talea.
    fn assert_clean(&self) {
        assert_eq!(self.records(), Vec::<PathBuf>::new());
        for place in [self.layout.git_dir(), self.layout.root()] {
            assert_eq!(our_folders(place), Vec::<PathBuf>::new());
        }
    }
}

fn path(name: &str) -> RepositoryPath {
    RepositoryPath::parse(name).unwrap()
}

#[test]
fn files_go_back_if_who_moved_them_is_gone() {
    let place = Place::new();
    let names = ["a.txt", "deep/b.txt"];
    let move_all = move |layout: &RepositoryLayout, journal: &Journal| {
        let mut moved = MovedFiles::recorded(journal);
        moved.take(layout, &names.map(path)).unwrap();
        moved.remove_empty_folders(layout.root());
        moved
    };
    for name in names {
        place.write(name, "mine");
    }
    place.closing_during(move_all);
    assert!(!place.file("a.txt").exists() && !place.file("deep").exists());
    let left = place.reopen_until(|_| place.file("deep/b.txt").exists());
    assert!(left.is_empty());
    for name in names {
        assert_eq!(place.text(name).as_deref(), Some("mine"));
    }
    place.assert_clean();
    // Se al loro posto intanto c'è altro resta quello, e l'altro non serve più: non torna nemmeno dopo.
    place.closing_during(move_all);
    place.write("a.txt", "newer");
    place.reopen_until(|_| place.file("deep/b.txt").exists());
    assert_eq!(place.text("a.txt").as_deref(), Some("newer"));
    std::fs::remove_file(place.file("a.txt")).unwrap();
    assert!(return_moved_files(&place.layout, &place.journal).is_empty());
    assert_eq!(place.text("a.txt"), None);
}

/// L'utente ne ha già una copia: tornando sembrerebbero ancora modificati.
#[test]
fn files_copied_elsewhere_do_not_come_back() {
    let place = Place::new();
    place.write("a.txt", "mine");
    place.closing_during(|layout, journal| {
        let mut moved = MovedFiles::copied_elsewhere(journal);
        moved.take(layout, [&path("a.txt")]).unwrap();
        moved
    });
    let left = place.reopen_until(|_| place.file("a.txt").exists());
    assert!(left.is_empty());
    assert_eq!(place.text("a.txt"), None);
}

/// `git add` lo prenderebbe per un file nuovo dell'utente.
#[test]
fn a_file_that_was_not_finished_goes_away() {
    for name in ["a.txt", "deep/b.txt"] {
        let place = Place::new();
        place.write(name, "mine");
        place.closing_during(move |layout, journal| {
            let mut moved = MovedFiles::recorded(journal);
            let near = moved.create_beside(layout, &path(name)).unwrap();
            let near = near.into_temp_path().keep().unwrap();
            assert!(near.exists());
            moved.take(layout, [&path(name)]).unwrap();
            moved
        });
        place.reopen_until(|_| place.file(name).exists());
        let beside = std::fs::read_dir(place.file(name).parent().unwrap()).unwrap();
        let beside = beside.map(|entry| entry.unwrap().file_name());
        let ours = beside.filter(|name| name.to_string_lossy().starts_with(".talea-"));
        assert_eq!(ours.count(), 0, "{name}");
        place.assert_clean();
    }
}

/// Può averlo scritto l'utente: qualcuno lo deve ritrovare.
#[test]
fn a_file_that_cannot_go_back_is_told() {
    // Al suo posto ce n'è un altro, oppure non doveva più tornare.
    for (is_finished, now) in [(false, Some("new")), (true, Some("new")), (true, None)] {
        let place = Place::new();
        place.write("a.txt", "mine");
        let file = place.file("a.txt");
        place.closing_during(move |layout, journal| {
            let mut moved = MovedFiles::irreplaceable(journal);
            moved.take(layout, [&path("a.txt")]).unwrap();
            if let Some(now) = now {
                std::fs::write(file, now).unwrap();
            }
            if is_finished {
                moved.finish();
            }
            moved
        });
        // Finché non lo si porta altrove se ne parla ancora.
        for _ in 0..2 {
            let left = place.reopen_until(|left| !left.is_empty());
            assert_eq!(left.len(), 1, "{is_finished}, {now:?}");
            assert_eq!(place.text("a.txt").as_deref(), now);
        }
        let mut left = place.reopen_until(|left| !left.is_empty());
        let left = left.remove(0);
        assert_eq!(left.path(), &path("a.txt"));
        left.move_to(&place.file("deep/found.txt")).unwrap();
        assert_eq!(place.text("deep/found.txt").as_deref(), Some("mine"));
        place.assert_clean();
    }
}

/// Se uno non si può spostare, quello dopo non prende il suo nome.
#[test]
fn every_file_has_its_own_number() {
    let place = Place::new();
    place.write("b.txt", "mine");
    place.closing_during(|layout, journal| {
        let mut moved = MovedFiles::irreplaceable(journal);
        // Come se un altro programma lo tenesse aperto.
        let missing = layout.root().join("a.txt");
        moved
            .move_away(layout, &path("a.txt"), &missing)
            .unwrap_err();
        moved.take(layout, [&path("b.txt")]).unwrap();
        moved
    });
    let left = place.reopen_until(|_| place.file("b.txt").exists());
    assert!(left.is_empty());
    assert_eq!(place.text("a.txt"), None);
    assert_eq!(place.text("b.txt").as_deref(), Some("mine"));
}

/// Dove i dati di git stanno su un altro disco i file si spostano accanto agli altri.
#[test]
fn files_moved_beside_the_others_go_back_too() {
    let place = Place::new();
    let mut folders =
        Folders::create(&place.layout, &place.journal, Returning::ToTheirPlace).unwrap();
    let beside = folders.beside(&place.layout).unwrap().to_owned();
    // `git add` non li deve vedere.
    let ignored = std::fs::read_to_string(beside.join(".gitignore")).unwrap();
    assert_eq!(ignored, "*\n");
    let record = folders.record.as_mut().unwrap();
    record.add(0, &path("a.txt")).unwrap();
    record.keep();
    std::fs::write(beside.join("0"), "mine").unwrap();
    let Folders {
        beside,
        hidden,
        record,
    } = folders;
    for folder in [beside.unwrap(), hidden] {
        let _ = folder.keep();
    }
    drop(record);
    place.reopen_until(|_| place.file("a.txt").exists());
    assert_eq!(place.text("a.txt").as_deref(), Some("mine"));
    place.assert_clean();
}

/// Ciò che si trova in un repository può averlo preparato chiunque, anche fra i dati di git: basta un archivio, e la sua
/// cartella di lavoro può essere quella personale di chi lo apre.
#[test]
fn what_a_repository_says_does_not_count() {
    let place = Place::new();
    let record = |folder: &Path| {
        let root = place.layout.root().display().to_string();
        let folder = folder.display().to_string();
        let lines = [
            ("root", &*root),
            ("folder", &folder),
            ("0", "planted"),
            ("0", ".git/hooks/x"),
        ];
        let lines = lines.map(|(what, place)| format!("{what}\0{place}\0"));
        lines.concat()
    };
    for parent in [place.layout.git_dir(), place.layout.root()] {
        let forged = parent.join(".talea-moved-forged");
        std::fs::create_dir(&forged).unwrap();
        std::fs::write(forged.join("0"), "planted").unwrap();
        for name in ["places", "record"] {
            std::fs::write(forged.join(name), record(&forged)).unwrap();
        }
    }
    std::fs::create_dir(place.home.path().join("moving")).unwrap();
    assert!(return_moved_files(&place.layout, &place.journal).is_empty());
    assert_eq!(place.text("planted"), None);
    assert_eq!(place.text(".git/hooks/x"), None);
    // Nel progetto non si toglie nulla che non sia di Talea.
    assert!(place.file(".talea-moved-forged/0").exists());
}

/// Nemmeno un registro vero porta un file fra i dati di git, o in un altro repository.
#[test]
fn a_record_leads_only_to_its_own_files() {
    let place = Place::new();
    let other = Place::new();
    let folder = place.layout.git_dir().join(".talea-moved-1");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("0"), "mine").unwrap();
    let moving = place.home.path().join("moving");
    std::fs::create_dir(&moving).unwrap();
    let lines = |root: &Path, name: &str| {
        let (root, folder) = (root.display(), folder.display());
        format!("root\0{root}\0folder\0{folder}\0{name}\0cut")
    };
    let cases = [
        lines(place.layout.root(), "0\0.git/hooks/pre-commit"),
        lines(place.layout.root(), "0\0../outside"),
        lines(place.layout.root(), "../../secret\0a.txt"),
        lines(place.layout.root(), "new\0.git/config"),
        lines(other.layout.root(), "0\0a.txt"),
        String::new(),
    ];
    place.write(".git/config", "kept");
    for text in cases {
        std::fs::write(moving.join("record"), &text).unwrap();
        for layout in [&place.layout, &other.layout] {
            assert!(return_moved_files(layout, &place.journal).is_empty());
        }
        assert!(folder.join("0").exists(), "{text:?}");
        assert_eq!(place.text(".git/config").as_deref(), Some("kept"));
    }
}
