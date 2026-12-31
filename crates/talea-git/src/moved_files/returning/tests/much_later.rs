//! Dopo una chiusura improvvisa passa molto tempo, o il progetto cambia posto, prima che qualcuno lo riapra.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use talea_core::RepositoryLayout;

use super::super::super::tests::{layout_of, our_folders, repository};
use super::super::super::{Journal, MovedFiles, return_moved_files};
use super::{Place, path};

/// È passato molto tempo da quando Talea si è chiusa.
fn make_old(records: &[PathBuf]) {
    let long_ago = SystemTime::now() - Duration::from_hours(20 * 24);
    for record in records {
        let file = std::fs::File::options().write(true).open(record).unwrap();
        file.set_modified(long_ago).unwrap();
    }
}

/// Ciò che aspetta in un repository non dipende da quando lo si riapre, né da ciò che intanto si fa negli altri. Le copie
/// che l'utente ha già altrove invece dopo un po' spariscono.
#[test]
fn time_takes_away_only_what_nobody_needs() {
    type Start = fn(&Journal) -> MovedFiles;
    let cases: [(Start, bool); 3] = [
        (MovedFiles::recorded, true),
        (MovedFiles::irreplaceable, true),
        (MovedFiles::copied_elsewhere, false),
    ];
    for (start, is_needed) in cases {
        let place = Place::new();
        place.write("a.txt", "mine");
        place.closing_during(move |layout, journal| {
            let mut moved = start(journal);
            moved.take(layout, [&path("a.txt")]).unwrap();
            moved
        });
        make_old(&place.records());
        let other = place.home.path().join("other");
        std::fs::create_dir(&other).unwrap();
        let other = repository(&other);
        std::fs::write(other.root().join("b.txt"), "theirs").unwrap();
        let mut moved = MovedFiles::recorded(&place.journal);
        moved.take(&other, [&path("b.txt")]).unwrap();
        moved.put_back();
        drop(moved);
        assert_eq!(our_folders(place.layout.git_dir()).len(), 1);
        assert_eq!(place.records().len(), 1);
        let is_done = |place: &Place| our_folders(place.layout.git_dir()).is_empty();
        let left = place.reopen_until(|_| is_done(&place));
        assert!(left.is_empty());
        assert_eq!(place.text("a.txt").is_some(), is_needed);
        place.assert_clean();
    }
}

/// Dopo una chiusura improvvisa l'utente può dare un altro nome alla cartella, o farne una copia prima di riaprirla.
#[test]
fn files_go_back_wherever_the_project_is_now() {
    for is_copied in [false, true] {
        let mut place = Place::new();
        place.write("deep/a.txt", "mine");
        place.closing_during(|layout, journal| {
            let mut moved = MovedFiles::irreplaceable(journal);
            moved.take(layout, [&path("deep/a.txt")]).unwrap();
            moved
        });
        let before = place.layout.clone();
        let elsewhere = place.home.path().join("elsewhere");
        if is_copied {
            copy_folder(before.root(), &elsewhere);
        } else {
            std::fs::rename(before.root(), &elsewhere).unwrap();
        }
        make_old(&place.records());
        place.layout = layout_of(&elsewhere);
        place.reopen_until(|_| place.file("deep/a.txt").exists());
        assert_eq!(place.text("deep/a.txt").as_deref(), Some("mine"));
        assert_eq!(our_folders(place.layout.git_dir()), Vec::<PathBuf>::new());
        if is_copied {
            // L'originale aspetta ancora i suoi.
            place.layout = before;
            place.reopen_until(|_| place.file("deep/a.txt").exists());
            assert_eq!(place.text("deep/a.txt").as_deref(), Some("mine"));
        }
        place.assert_clean();
    }
}

/// L'utente dà un altro nome alla cartella, e al suo posto clona di nuovo il progetto.
#[test]
fn a_new_project_in_the_same_place_does_not_make_the_files_forgotten() {
    let mut place = Place::new();
    place.write("a.txt", "mine");
    place.closing_during(|layout, journal| {
        let mut moved = MovedFiles::irreplaceable(journal);
        moved.take(layout, [&path("a.txt")]).unwrap();
        moved
    });
    let elsewhere = place.home.path().join("elsewhere");
    std::fs::rename(place.layout.root(), &elsewhere).unwrap();
    std::fs::create_dir(place.layout.root()).unwrap();
    let new = repository(place.layout.root());
    make_old(&place.records());
    std::fs::write(new.root().join("b.txt"), "theirs").unwrap();
    let mut moved = MovedFiles::recorded(&place.journal);
    moved.take(&new, [&path("b.txt")]).unwrap();
    moved.put_back();
    drop(moved);
    assert!(return_moved_files(&new, &place.journal).is_empty());
    assert_eq!(place.text("a.txt"), None);
    place.layout = layout_of(&elsewhere);
    place.reopen_until(|_| place.file("a.txt").exists());
    assert_eq!(place.text("a.txt").as_deref(), Some("mine"));
}

/// Più cartelle di lavoro possono portare agli stessi dati di git: i file tornano in quella da cui vengono.
#[test]
fn files_do_not_go_to_another_folder_of_the_same_repository() {
    let place = Place::new();
    place.write("a.txt", "mine");
    place.closing_during(|layout, journal| {
        let mut moved = MovedFiles::irreplaceable(journal);
        moved.take(layout, [&path("a.txt")]).unwrap();
        moved
    });
    let second = place.home.path().join("second");
    std::fs::create_dir(&second).unwrap();
    let git_dir = place.layout.git_dir();
    std::fs::write(
        second.join(".git"),
        format!("gitdir: {}\n", git_dir.display()),
    )
    .unwrap();
    let other = RepositoryLayout::WorkTree {
        work_tree: second.clone(),
        git_dir: git_dir.to_owned(),
        common_dir: git_dir.to_owned(),
    };
    for _ in 0..3 {
        assert!(return_moved_files(&other, &place.journal).is_empty());
        assert!(!second.join("a.txt").exists());
    }
    place.reopen_until(|_| place.file("a.txt").exists());
    assert_eq!(place.text("a.txt").as_deref(), Some("mine"));
    place.assert_clean();
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let place = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &place);
        } else {
            std::fs::copy(entry.path(), place).unwrap();
        }
    }
}
