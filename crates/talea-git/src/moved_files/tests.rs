use std::path::Path;
use std::time::{Duration, SystemTime};

use talea_core::{RepositoryLayout, RepositoryPath};

use super::{MovedFiles, TIME_TO_LOOK_FOR_THEM};
use crate::stamps::Stamps;

pub fn repository(root: &Path) -> RepositoryLayout {
    std::fs::create_dir(root.join(".git")).unwrap();
    RepositoryLayout::WorkTree {
        work_tree: root.to_owned(),
        git_dir: root.join(".git"),
        common_dir: root.join(".git"),
    }
}

#[test]
fn a_file_saved_in_the_meantime_is_noticed_and_goes_back() {
    let folder = tempfile::tempdir().unwrap();
    let layout = repository(folder.path());
    let paths = ["a.txt", "deep/b.txt", "missing.txt"];
    let paths = paths.map(|name| RepositoryPath::parse(name).unwrap());
    std::fs::create_dir(folder.path().join("deep")).unwrap();
    let [a, b] = ["a.txt", "deep/b.txt"].map(|name| folder.path().join(name));
    for file in [&a, &b] {
        std::fs::write(file, "before").unwrap();
    }
    // Come quelli che Git LFS non lascia cambiare senza averli prenotati.
    let mut permissions = a.metadata().unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&a, permissions).unwrap();
    let seen = Stamps::of(&layout, &paths);
    for is_saved in [false, true] {
        if is_saved {
            std::fs::write(&b, "saved now").unwrap();
        }
        let mut moved = MovedFiles::default();
        moved.take(&layout, &paths).unwrap();
        moved.remove_empty_folders(folder.path());
        assert!(!a.exists() && !b.parent().unwrap().exists());
        assert_eq!(moved.are_as_seen(&seen), !is_saved);
        moved.put_back();
    }
    assert!(a.metadata().unwrap().permissions().readonly());
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "before");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "saved now");
    let mut moved = MovedFiles::default();
    moved.take(&layout, &paths).unwrap();
    drop(moved);
    assert!(!a.exists() && !b.exists());
    let left = std::fs::read_dir(folder.path().join(".git")).unwrap();
    assert_eq!(left.count(), 0);
}

#[test]
fn what_was_left_behind_goes_away_after_a_while() {
    let folder = tempfile::tempdir().unwrap();
    let layout = repository(folder.path());
    let path = RepositoryPath::parse("a.txt").unwrap();
    let left = |name: &str, age: Duration| {
        let left = folder.path().join(".git").join(name);
        std::fs::create_dir(&left).unwrap();
        set_age(&left, age);
        left
    };
    let old = left(
        ".talea-moved-old",
        TIME_TO_LOOK_FOR_THEM + Duration::from_hours(1),
    );
    let recent = left(".talea-moved-recent", Duration::from_hours(1));
    let other = left("other", TIME_TO_LOOK_FOR_THEM + Duration::from_hours(1));
    std::fs::write(folder.path().join("a.txt"), "before").unwrap();
    MovedFiles::default().take(&layout, [&path]).unwrap();
    assert!(!old.exists());
    assert!(recent.exists() && other.exists());
}

#[cfg(unix)]
fn set_age(folder: &Path, age: Duration) {
    let folder = std::fs::File::open(folder).unwrap();
    folder.set_modified(SystemTime::now() - age).unwrap();
}

#[cfg(windows)]
fn set_age(folder: &Path, age: Duration) {
    use std::os::windows::fs::OpenOptionsExt;
    // Senza chiedere questo una cartella non si apre.
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let mut options = std::fs::File::options();
    let options = options.write(true).custom_flags(BACKUP_SEMANTICS);
    let folder = options.open(folder).unwrap();
    folder.set_modified(SystemTime::now() - age).unwrap();
}

#[test]
fn only_the_newer_ones_go_back() {
    let folder = tempfile::tempdir().unwrap();
    let layout = repository(folder.path());
    let paths = ["a.txt", "b.txt"].map(|name| RepositoryPath::parse(name).unwrap());
    let [a, b] = ["a.txt", "b.txt"].map(|name| folder.path().join(name));
    for file in [&a, &b] {
        std::fs::write(file, "before").unwrap();
    }
    let seen = Stamps::of(&layout, &paths);
    std::fs::write(&b, "saved now").unwrap();
    let mut moved = MovedFiles::default();
    moved.take(&layout, &paths).unwrap();
    moved.put_newer_back(&seen);
    drop(moved);
    assert!(!a.exists());
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "saved now");
}

#[test]
fn a_newer_file_is_not_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let layout = repository(folder.path());
    let path = RepositoryPath::parse("a.txt").unwrap();
    let file = folder.path().join("a.txt");
    std::fs::write(&file, "before").unwrap();
    let mut moved = MovedFiles::default();
    moved.take(&layout, [&path]).unwrap();
    std::fs::write(&file, "newer").unwrap();
    moved.put_back();
    drop(moved);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "newer");
    // Quello di prima si ritrova.
    let kept = std::fs::read_dir(folder.path().join(".git")).unwrap();
    assert_eq!(kept.count(), 1);
}

/// Dove i dati di git stanno su un altro disco i file si spostano accanto agli altri, e `git add` non li deve vedere.
#[test]
fn moved_files_stay_out_of_the_project() {
    let folder = tempfile::tempdir().unwrap();
    let layout = repository(folder.path());
    let mut moved = MovedFiles::recorded();
    moved.folder(0, layout.git_dir()).unwrap();
    moved.folder(1, layout.root()).unwrap();
    let ours = super::our_folders(layout.root());
    let ignored = std::fs::read_to_string(ours[0].join(".gitignore")).unwrap();
    assert_eq!(ignored, "*\n");
    moved.keep_folders();
    // Rimaste vuote, spariscono appena nessuno le usa più.
    for place in [layout.git_dir(), layout.root()] {
        let start = std::time::Instant::now();
        while !super::our_folders(place).is_empty() {
            assert!(super::return_moved_files(&layout).is_empty());
            assert!(start.elapsed() < Duration::from_secs(5));
        }
    }
}
