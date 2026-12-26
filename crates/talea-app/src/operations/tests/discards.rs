//! Scarti, e il loro ritorno indietro.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::Bench;

/// Fine riga di Windows, byte che non sono testo e un file nuovo in una cartella nuova.
#[tokio::test]
async fn discarded_files_come_back_byte_for_byte() {
    let test = TestRepository::with_commit();
    test.write("windows.txt", "a\r\nb\r\n");
    test.write("deleted.txt", "gone\n");
    test.commit("Second");
    test.git(&["config", "core.autocrlf", "true"]);
    test.write("windows.txt", "mixed\r\nline\nends\r\n");
    std::fs::write(test.work_tree().join("README.md"), b"\xff\0binary").unwrap();
    std::fs::remove_file(test.work_tree().join("deleted.txt")).unwrap();
    test.write("new/folder/file.txt", "new\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let files = [
        "windows.txt",
        "README.md",
        "deleted.txt",
        "new/folder/file.txt",
    ];

    bench.call("discard.files", json!({ "files": files })).await;

    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
    assert!(!bench.test.work_tree().join("new").exists());
    let trashed = std::fs::read(bench.test.parent().join("trash/file.txt"));
    assert_eq!(trashed.unwrap(), b"new\n");
    let undone = bench.call("undo.last", json!({})).await;
    assert_eq!(undone["change"], json!({ "kind": "discard", "files": 4 }));
    assert_eq!(bench.picture(), before);
}

#[tokio::test]
async fn everything_is_discarded_and_the_stage_comes_back_too() {
    let test = TestRepository::with_commit();
    test.write("moved.txt", "a long enough line to recognise the file\n");
    test.commit("Second");
    test.git(&["mv", "moved.txt", "renamed.txt"]);
    test.write("README.md", "staged\n");
    test.write("added.txt", "added\n");
    test.git(&["add", "--all"]);
    test.write("README.md", "staged and changed\n");
    test.write("announced.txt", "announced\n");
    test.git(&["add", "--intent-to-add", "announced.txt"]);
    test.write("untracked.txt", "untracked\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();

    bench.call("discard.all", json!({})).await;

    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
    for new in ["added.txt", "announced.txt", "untracked.txt"] {
        let trashed = bench.test.parent().join("trash").join(new);
        assert!(trashed.exists(), "{new} is not in the trash");
    }
    bench.call("undo.last", json!({})).await;
    let after = bench.picture();
    // Un nome solo annunciato (`add -N`) torna come file nuovo: git non sa conservarlo.
    let is_announced = |line: &str| line.ends_with(" announced.txt");
    let without = |picture: Vec<String>| -> Vec<String> {
        let lines = picture.iter().map(|part| {
            let lines = part.lines().filter(|line| !is_announced(line));
            lines.collect::<Vec<_>>().join("\n")
        });
        let mut lines: Vec<_> = lines.filter(|line| !line.is_empty()).collect();
        lines.sort();
        lines
    };
    assert_eq!(without(after), without(before));
}

/// Lavoro nuovo non va mai perso, neppure annullando.
#[tokio::test]
async fn undo_is_refused_after_something_else_changed() {
    let bench = Bench::new(TestRepository::with_commit()).await;
    bench.test.write("README.md", "first idea\n");
    let files = json!({ "files": ["README.md"] });
    bench.call("discard.files", files.clone()).await;
    bench.test.write("README.md", "better idea\n");
    let refused = bench.try_call("undo.last", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::UndoNotPossible));
    assert_eq!(bench.test.read("README.md").unwrap(), b"better idea\n");
    assert_eq!(bench.next_undo().await, "discard");

    let input = json!({ "message": "Mine", "files": ["README.md"] });
    bench.call("commit.create", input).await;
    bench
        .test
        .git(&["commit", "--quiet", "--allow-empty", "--message", "Theirs"]);
    let refused = bench.try_call("undo.last", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::UndoNotPossible));
    assert_eq!(bench.test.git(&["log", "-1", "--format=%s"]), "Theirs");

    let gone = bench.try_call("discard.files", files).await;
    assert_eq!(gone, Err(ErrorCode::FilesChanged));
}

/// Per riscrivere un file git eliminerebbe la cartella che ne ha preso il posto, con ciò che contiene.
#[tokio::test]
async fn what_replaced_a_discarded_file_is_never_deleted() {
    let test = TestRepository::with_commit();
    test.write("folder/file.txt", "file\n");
    test.commit("Second");
    test.git(&["config", "core.excludesFile", "../ignored"]);
    std::fs::write(test.parent().join("ignored"), "secret\nfolder\n").unwrap();
    std::fs::remove_file(test.work_tree().join("README.md")).unwrap();
    test.write("README.md/secret", "never seen by git\n");
    std::fs::remove_dir_all(test.work_tree().join("folder")).unwrap();
    test.write("folder", "a file now\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();

    for (operation, input) in [
        ("discard.files", json!({ "files": ["README.md"] })),
        ("discard.files", json!({ "files": ["folder/file.txt"] })),
        ("discard.all", json!({})),
    ] {
        let refused = bench.try_call(operation, input).await;
        assert_eq!(refused, Err(ErrorCode::FileObstructed), "{operation}");
    }
    assert_eq!(bench.picture(), before);
    let kept = bench.test.read("README.md/secret").unwrap();
    assert_eq!(kept, b"never seen by git\n");
}

#[tokio::test]
async fn other_repositories_inside_this_one_are_left_alone() {
    let test = TestRepository::with_commit();
    test.write("inner/file.txt", "inner\n");
    test.git(&["init", "--quiet", "inner"]);
    test.write("untracked.txt", "untracked\n");
    let bench = Bench::new(test).await;

    bench.call("discard.all", json!({})).await;

    assert_eq!(bench.test.git(&["status", "--porcelain"]), "?? inner/");
    assert!(bench.test.read("inner/file.txt").is_some());
    bench.call("undo.last", json!({})).await;
    assert!(bench.test.read("untracked.txt").is_some());
}

#[tokio::test]
async fn everything_can_be_discarded_before_the_first_commit() {
    let test = TestRepository::unborn();
    test.write("staged.txt", "staged\n");
    test.git(&["add", "--all"]);
    test.write("new.txt", "new\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();

    bench.call("discard.all", json!({})).await;
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}

/// Con lo sparse checkout alcuni file non ci sono di proposito: non devono sembrare eliminati.
#[tokio::test]
async fn files_left_out_on_purpose_stay_out() {
    let test = TestRepository::with_commit();
    test.write("out/file.txt", "out\n");
    test.write("in/file.txt", "in\n");
    test.commit("Second");
    test.git(&["sparse-checkout", "set", "in"]);
    test.write("in/file.txt", "changed\n");
    test.git(&["add", "--all"]);
    let bench = Bench::new(test).await;
    let status = bench.test.git(&["status", "--porcelain"]);

    bench.call("discard.all", json!({})).await;
    bench.call("undo.last", json!({})).await;

    assert_eq!(bench.test.git(&["status", "--porcelain"]), status);
    assert!(bench.test.read("out/file.txt").is_none());
}

/// Lo stage può contenere una versione che non esiste in nessun altro posto.
#[tokio::test]
async fn undo_does_not_overwrite_a_new_stage() {
    let test = TestRepository::with_commit();
    test.write("README.md", "discarded\n");
    let bench = Bench::new(test).await;
    bench.call("discard.all", json!({})).await;
    bench.test.write("other.txt", "only in the stage\n");
    bench.test.git(&["add", "--all"]);
    std::fs::remove_file(bench.test.work_tree().join("other.txt")).unwrap();

    bench.call("undo.last", json!({})).await;

    assert_eq!(bench.text("README.md").unwrap(), "discarded\n");
    let staged = bench.test.git(&["show", ":other.txt"]);
    assert_eq!(staged, "only in the stage");
}

/// Su Windows un file aperto in un altro programma non si può sostituire: git si ferma dopo averne già
/// riscritti altri.
#[cfg(windows)]
#[tokio::test]
async fn a_file_in_use_leaves_everything_as_it_was() {
    use std::os::windows::fs::OpenOptionsExt;

    /// Permette agli altri di leggere e scrivere, ma non di eliminare: fanno così molti editor.
    const SHARE_READ_AND_WRITE: u32 = 3;

    let test = TestRepository::with_commit();
    for name in ["a.txt", "z.txt"] {
        test.write(name, "first\n");
    }
    test.commit("Second");
    for name in ["README.md", "a.txt", "new.txt", "z.txt"] {
        test.write(name, "changed\n");
    }
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_AND_WRITE)
        .open(bench.test.work_tree().join("README.md"))
        .unwrap();

    let files = json!({ "files": ["README.md", "a.txt", "new.txt", "z.txt"] });
    for (operation, input) in [("discard.files", files), ("discard.all", json!({}))] {
        let refused = bench.try_call(operation, input).await;
        assert_eq!(refused, Err(ErrorCode::FileNotWritable), "{operation}");
        assert_eq!(bench.picture(), before, "{operation}");
        assert_eq!(bench.next_undo().await, Value::Null);
    }
    drop(held);
    bench.call("discard.all", json!({})).await;
}
