use std::path::PathBuf;
use std::time::{Duration, Instant};

use talea_core::{RepositoryLayout, RepositoryPath};

use super::super::tests::{our_folders, repository};
use super::super::{Folders, Journal, MovedFiles, Returning};
use super::return_moved_files;

mod forged;
mod much_later;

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
            return_moved_files(&layout, &journal);
            std::panic::resume_unwind(Box::new("closed"));
        });
        interrupted.join().unwrap_err();
    }

    /// Fuori da Windows un processo che un'altra prova sta avviando tiene prenotato anche questo registro, finché non è
    /// partito davvero.
    fn reopen_until(&self, is_done: impl Fn() -> bool) {
        let start = Instant::now();
        loop {
            return_moved_files(&self.layout, &self.journal);
            if is_done() || start.elapsed() > Duration::from_secs(5) {
                return;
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
    place.reopen_until(|| place.file("deep/b.txt").exists());
    for name in names {
        assert_eq!(place.text(name).as_deref(), Some("mine"));
    }
    place.assert_clean();
    // Se al loro posto intanto c'è altro resta quello, e l'altro non serve più: non torna nemmeno dopo.
    place.closing_during(move_all);
    place.write("a.txt", "newer");
    place.reopen_until(|| place.file("deep/b.txt").exists());
    assert_eq!(place.text("a.txt").as_deref(), Some("newer"));
    std::fs::remove_file(place.file("a.txt")).unwrap();
    return_moved_files(&place.layout, &place.journal);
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
    place.reopen_until(|| place.file("a.txt").exists());
    assert_eq!(place.text("a.txt"), None);
}

/// Se uno non si può spostare, quello dopo non prende il suo nome.
#[test]
fn every_file_has_its_own_number() {
    let place = Place::new();
    place.write("b.txt", "mine");
    place.closing_during(|layout, journal| {
        let mut moved = MovedFiles::recorded(journal);
        // Come se un altro programma lo tenesse aperto.
        let missing = layout.root().join("a.txt");
        moved
            .move_away(layout, &path("a.txt"), &missing)
            .unwrap_err();
        moved.take(layout, [&path("b.txt")]).unwrap();
        moved
    });
    place.reopen_until(|| place.file("b.txt").exists());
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
    place.reopen_until(|| place.file("a.txt").exists());
    assert_eq!(place.text("a.txt").as_deref(), Some("mine"));
    place.assert_clean();
}
