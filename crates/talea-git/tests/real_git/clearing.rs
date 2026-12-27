//! File che tornano all'ultimo commit, mentre qualcuno ne salva uno o lo tiene aperto.

use talea_core::{ChosenFiles, RepositoryPath};
use talea_git::{Clearing, GitError, Stamps, clear_files};
use talea_testkit::TestRepository;

use super::Workshop;

/// Li ha cambiati l'utente. L'ultimo non è in nessun commit.
const NAMES: [&str; 3] = ["README.md", "other.txt", "new.txt"];

async fn with_changes() -> (Workshop, ChosenFiles) {
    let test = TestRepository::with_commit();
    test.write("other.txt", "other\n");
    test.commit("Other");
    for name in NAMES {
        test.write(name, "mine\n");
    }
    test.git(&["add", "other.txt"]);
    let paths = NAMES.map(|name| RepositoryPath::parse(name).unwrap());
    let files = ChosenFiles::try_from(paths.to_vec()).unwrap();
    (Workshop::new(test).await, files)
}

fn text(test: &TestRepository, name: &str) -> Option<String> {
    let content = test.read(name)?;
    Some(String::from_utf8(content).unwrap())
}

#[tokio::test]
async fn files_go_back_to_the_last_commit() {
    for clearing in [Clearing::AllOrNone, Clearing::WhatIsPossible] {
        let (Workshop { test, git, layout }, files) = with_changes().await;
        let seen = Stamps::of(&layout, files.iter());
        let cleared = clear_files(&git, &layout, &files, &seen, clearing).await;
        cleared.unwrap();
        assert_eq!(test.git(&["status", "--porcelain"]), "", "{clearing:?}");
        assert_eq!(text(&test, "new.txt"), None, "{clearing:?}");
    }
}

/// Non è più il file che si è guardato: resta. Degli altri decide chi li toglie.
#[tokio::test]
async fn a_file_saved_in_the_meantime_stays() {
    for clearing in [Clearing::AllOrNone, Clearing::WhatIsPossible] {
        for saved in NAMES {
            let (Workshop { test, git, layout }, files) = with_changes().await;
            let committed = test.git(&["show", "HEAD:README.md"]) + "\n";
            let seen = Stamps::of(&layout, files.iter());
            test.write(saved, "saved now\n");
            let cleared = clear_files(&git, &layout, &files, &seen, clearing).await;
            assert!(
                matches!(cleared, Err(GitError::Outdated { .. })),
                "{clearing:?}, {saved}: {cleared:?}"
            );
            for (name, before) in [
                ("README.md", Some(committed)),
                ("other.txt", Some("other\n".to_owned())),
                ("new.txt", None),
            ] {
                let expected = match clearing {
                    _ if name == saved => Some("saved now\n".to_owned()),
                    Clearing::AllOrNone => Some("mine\n".to_owned()),
                    Clearing::WhatIsPossible => before,
                };
                assert_eq!(text(&test, name), expected, "{clearing:?}, {saved}: {name}");
            }
            // Non resta nulla fra i dati di git.
            let moved = std::fs::read_dir(test.work_tree().join(".git")).unwrap();
            let mut names = moved.map(|entry| entry.unwrap().file_name());
            assert!(!names.any(|name| name.to_string_lossy().starts_with(".talea")));
        }
    }
}
