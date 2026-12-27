//! Riconoscere chi ha scritto un file: git o un altro programma.

use std::collections::BTreeSet;

use talea_core::RepositoryPath;
use talea_git::{is_stage_of_git, known_contents, moved_from, staged_as_in, written_from};
use talea_testkit::TestRepository;

use super::Workshop;

fn paths(names: &[&str]) -> Vec<RepositoryPath> {
    let names = names.iter().map(|name| RepositoryPath::parse(*name));
    names.collect::<Option<_>>().unwrap()
}

fn set(names: &[&str]) -> BTreeSet<RepositoryPath> {
    paths(names).into_iter().collect()
}

/// `main` e `topic` hanno cambiato due righe lontane di `both.txt`; `main` ha rinominato la cartella `old` in
/// `new`, e `topic` ci ha aggiunto un file.
async fn merged() -> Workshop {
    let test = TestRepository::with_commit();
    let lines = |first: &str, last: &str| format!("{first}\nb\nc\nd\ne\nf\ng\n{last}\n");
    test.write("both.txt", &lines("a", "h"));
    for name in ["one.txt", "two.txt"] {
        test.write(&format!("old/{name}"), name);
    }
    test.commit("Start");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("both.txt", &lines("TOPIC", "h"));
    test.write("old/three.txt", "three\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("both.txt", &lines("a", "MAIN"));
    test.git(&["mv", "old", "new"]);
    test.commit("Main");
    test.git(&["config", "merge.directoryRenames", "true"]);
    test.git(&["merge", "--quiet", "--no-commit", "topic"]);
    Workshop::new(test).await
}

/// Il contenuto unito non è in nessun commit, ma git ce l'ha.
#[tokio::test]
async fn git_knows_what_it_has_merged() {
    let Workshop { test, git, layout } = merged().await;
    test.write("mine.txt", "just saved\n");
    test.write("README.md", "just saved\n");
    let files = ["both.txt", "new/three.txt", "mine.txt", "README.md"];
    let known = known_contents(&git, &layout, paths(&files)).await;
    assert_eq!(known.unwrap(), set(&["both.txt", "new/three.txt"]));
    let written = written_from(&git, &layout, "topic", paths(&files)).await;
    assert_eq!(written.unwrap(), BTreeSet::new());
    let same = staged_as_in(git.reader(), &layout, "AUTO_MERGE", &paths(&["both.txt"])).await;
    assert_eq!(same.unwrap(), set(&["both.txt"]));
}

/// Un file portato in una cartella rinominata non è una copia fatta dall'utente.
#[tokio::test]
async fn a_moved_file_is_not_a_copy() {
    let Workshop { test, git, layout } = merged().await;
    assert_eq!(test.read("old/three.txt"), None);
    test.write("elsewhere/README.md", "first\n");
    let files = paths(&["new/three.txt", "elsewhere/README.md"]);
    let moved = moved_from(&git, &layout, "topic", files).await;
    assert_eq!(moved.unwrap(), set(&["new/three.txt"]));
}

/// Mettere in stage un file non registra le cartelle dello stage, un'unione sì.
#[tokio::test]
async fn a_stage_changed_by_someone_else_is_recognised() {
    let Workshop { test, git, layout } = merged().await;
    let objects = || test.git(&["count-objects", "--verbose"]);
    let before = objects();
    assert!(is_stage_of_git(&git, &layout).await.unwrap());
    test.write("mine.txt", "mine\n");
    test.git(&["add", "mine.txt"]);
    let after = objects();
    assert_ne!(after, before);
    // La seconda volta non deve averle registrate la prima.
    for _ in 0..2 {
        assert!(!is_stage_of_git(&git, &layout).await.unwrap());
    }
    assert_eq!(objects(), after);
}

/// Un altro programma tiene un file tutto per sé: gli altri tornano comunque.
#[cfg(windows)]
#[tokio::test]
async fn a_file_that_cannot_be_read_does_not_stop_the_others() {
    use std::os::windows::fs::OpenOptionsExt;

    use talea_core::ChosenFiles;
    use talea_git::{Purpose, SavedFiles, Stamps};

    let test = TestRepository::with_commit();
    for name in ["a.txt", "b.txt", "c.txt"] {
        test.write(name, "before\n");
    }
    let Workshop { test, git, layout } = Workshop::new(test).await;
    let files = ChosenFiles::try_from(paths(&["a.txt", "b.txt", "c.txt"])).unwrap();
    let saved = SavedFiles::read(&git, &layout, &files, Purpose::Keep).await;
    let saved = saved.unwrap();
    for name in ["a.txt", "b.txt", "c.txt"] {
        test.write(name, "after\n");
    }
    let mut options = std::fs::File::options();
    let options = options.read(true).share_mode(0);
    let held = options.open(test.work_tree().join("b.txt")).unwrap();
    let seen = Stamps::of(&layout, files.iter());
    saved.restore(&git, &layout, &seen).await.unwrap_err();
    let copy = SavedFiles::read(&git, &layout, &files, Purpose::Keep).await;
    copy.unwrap_err();
    drop(held);
    assert_eq!(test.read("a.txt").unwrap(), b"before\n");
    assert_eq!(test.read("b.txt").unwrap(), b"after\n");
    assert_eq!(test.read("c.txt").unwrap(), b"before\n");
}
