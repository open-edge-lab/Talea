//! Registri che non ha scritto Talea, o che portano altrove.

use std::path::Path;

use super::super::return_moved_files;
use super::Place;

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
    // Conta dove si trovano i file, non la cartella scritta nel registro.
    let text = lines(other.layout.root(), "0\0a.txt");
    std::fs::write(moving.join("record"), text).unwrap();
    assert!(return_moved_files(&other.layout, &place.journal).is_empty());
    assert!(folder.join("0").exists());
    assert!(return_moved_files(&place.layout, &place.journal).is_empty());
    assert_eq!(place.text("a.txt").as_deref(), Some("mine"));
    assert_eq!(other.text("a.txt"), None);
}
