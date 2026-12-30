//! Il messaggio di un commit resta come lo ha scritto l'utente, anche dopo un conflitto: per git le righe che
//! cominciano con `#` sarebbero commenti suoi.

use serde_json::json;
use talea_git::faults::{Fault, Faults, Step};
use talea_testkit::TestRepository;

use super::bench::{Bench, conflicts, done, rebase_topic as rebase, side, with_topic};

const MESSAGES: [&str; 4] = [
    "#42 Main\n\nThe body",
    "#42 Main",
    "Main\n\nCloses:\n#42\n#43",
    "Main\n\nThe body",
];

/// L'ultimo commit di `main` si scontra con `topic`, e ha questo messaggio.
fn with_message(message: &str) -> TestRepository {
    let test = with_topic();
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("own.txt", "own\n");
    test.git(&["add", "--all"]);
    let options = ["--quiet", "--cleanup=verbatim", "--message", message];
    test.git(&[&["commit"][..], &options].concat());
    test
}

fn message_of(bench: &Bench, commit: &str) -> String {
    let format = "--format=%an, %at%n%B";
    bench.test.git(&["log", "--max-count=1", format, commit])
}

#[tokio::test]
async fn a_message_stays_as_it_is_during_a_rebase() {
    for message in MESSAGES {
        for is_last in [true, false] {
            let test = with_message(message);
            if !is_last {
                test.write("last.txt", "last\n");
                test.commit("#1 Last");
            }
            let written = if is_last { "main" } else { "main~1" };
            let bench = Bench::new(test).await;
            let (before, picture) = (message_of(&bench, written), bench.picture());
            let started = bench.call("rebase.start", rebase("keep")).await;
            assert_eq!(started, conflicts());
            bench.call("conflict.choose", side("theirs")).await;
            let outcome = bench.call("paused.continue", json!({})).await;
            assert_eq!(outcome, done(false), "{message:?}");
            assert_eq!(message_of(&bench, written), before);
            assert_eq!(bench.status().await["paused"], json!(null));
            bench.call("undo.last", json!({})).await;
            assert_eq!(bench.picture(), picture, "{message:?}");
        }
    }
}

#[tokio::test]
async fn a_message_stays_as_it_is_when_a_commit_is_copied() {
    for message in MESSAGES {
        let test = with_message(message);
        test.git(&["switch", "--quiet", "topic"]);
        let bench = Bench::new(test).await;
        let picture = bench.picture();
        let commit = bench.test.git(&["rev-parse", "main"]);
        let copy = json!({ "commit": commit, "localChanges": "keep" });
        assert_eq!(bench.call("commit.cherry_pick", copy).await, conflicts());
        bench.call("conflict.choose", side("theirs")).await;
        let outcome = bench.call("paused.continue", json!({})).await;
        assert_eq!(outcome, done(false), "{message:?}");
        assert_eq!(message_of(&bench, "HEAD"), message_of(&bench, "main"));
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.picture(), picture, "{message:?}");
    }
}

/// Una serie dal terminale, che scrive anche da dove viene ogni commit: quella riga non la mette l'utente, e resta.
#[tokio::test]
async fn a_series_goes_on_with_its_messages() {
    let test = with_message("#42 Main");
    test.write("last.txt", "last\n");
    test.commit("#43 Last");
    test.git(&["switch", "--quiet", "topic"]);
    let bench = Bench::new(test).await;
    bench.terminal(&["cherry-pick", "-x", "main~1", "main"]);
    bench.call("conflict.choose", side("theirs")).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    let origin = |commit: &str| {
        let commit = bench.test.git(&["rev-parse", commit]);
        format!("(cherry picked from commit {commit})")
    };
    for (copy, message, commit) in [
        ("HEAD", "#43 Last", "main"),
        ("HEAD~1", "#42 Main", "main~1"),
    ] {
        let found = bench
            .test
            .git(&["log", "--max-count=1", "--format=%B", copy]);
        assert_eq!(found, format!("{message}\n\n{}", origin(commit)));
    }
}

/// Un hook che rifiuta il commit lo rifiuta anche così, e il messaggio aspetta.
#[tokio::test]
async fn a_hook_can_still_refuse_it() {
    let test = with_message("#42 Main");
    test.git(&["switch", "--quiet", "topic"]);
    let bench = Bench::new(test).await;
    let copy = json!({ "commit": bench.test.git(&["rev-parse", "main"]), "localChanges": "keep" });
    bench.user_hook("commit-msg", "exit 0");
    assert_eq!(bench.call("commit.cherry_pick", copy).await, conflicts());
    bench.call("conflict.choose", side("theirs")).await;
    bench.user_hook("commit-msg", "echo 'no numbers in the title' >&2; exit 1");
    let refused = bench.call("paused.continue", json!({})).await;
    assert_eq!(refused["kind"], "refused");
    assert_eq!(refused["output"], "no numbers in the title");
    bench.user_hook("commit-msg", "exit 0");
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.subjects().split(", ").next(), Some("#42 Main"));
}

/// Il terminale si è fermato per correggere un commit (`edit`): la correzione finisce lì dentro, non in un altro.
#[tokio::test]
async fn a_corrected_commit_stays_one() {
    let test = with_message("#42 Main");
    let bench = Bench::new(test).await;
    let before = bench.subjects();
    let editor = "sequence.editor=sed -i -e '1s/^pick/edit/'";
    bench.terminal(&["-c", editor, "rebase", "--interactive", "HEAD~1"]);
    assert_eq!(bench.status().await["paused"]["kind"], "rebase");
    bench.test.write("own.txt", "corrected\n");
    let files = json!({ "files": ["own.txt"] });
    bench.call("stage.files", files).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.subjects(), before);
    assert_eq!(bench.test.git(&["show", "HEAD:own.txt"]), "corrected");
}

/// In un'altra codifica un messaggio copiato lo riscrive git, come ha sempre fatto: gli accenti contano più del titolo.
/// In un rebase restano tutti e due.
#[tokio::test]
async fn accents_survive_in_another_encoding() {
    let test = with_message("Other");
    test.git(&["config", "i18n.commitEncoding", "ISO-8859-1"]);
    let file = test.parent().join("message");
    std::fs::write(&file, b"#42 Caff\xe8\n\nLa pompa \xe8 rotta\n").unwrap();
    let message = format!("--file={}", file.display());
    let options = ["--amend", "--quiet", "--cleanup=verbatim", &message];
    test.git(&[&["commit"][..], &options].concat());
    let bench = Bench::new(test).await;
    let shown = "i18n.logOutputEncoding=UTF-8";
    let written = || bench.test.git(&["-c", shown, "log", "-1", "--format=%B"]);
    let copy = json!({ "commit": bench.test.git(&["rev-parse", "main"]), "localChanges": "keep" });

    assert_eq!(
        bench.call("rebase.start", rebase("keep")).await,
        conflicts()
    );
    bench.call("conflict.choose", side("theirs")).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(written(), "#42 Caffè\n\nLa pompa è rotta");

    bench.test.git(&["switch", "--quiet", "topic"]);
    assert_eq!(bench.call("commit.cherry_pick", copy).await, conflicts());
    bench.call("conflict.choose", side("theirs")).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(written().lines().last(), Some("La pompa è rotta"));
}

/// Il commit c'è già, e poi git non è riuscito ad andare avanti: continuando di nuovo si va avanti davvero.
#[tokio::test]
async fn a_commit_already_made_is_not_missing() {
    let test = with_message("#42 Main");
    test.write("last.txt", "last\n");
    test.commit("Last");
    let bench = Bench::new(test).await;
    bench.call("rebase.start", rebase("keep")).await;
    bench.call("conflict.choose", side("theirs")).await;
    let faults = Faults::at(Step::Changing, 1, Fault::Fail);
    let failed = faults.during(bench.try_call("paused.continue", json!({})));
    assert!(failed.await.unwrap().is_err());
    assert_eq!(faults.reached(Step::Changing)[..2], ["commit", "rebase"]);
    assert!(bench.subjects().starts_with("#42 Main, Topic"));
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert!(bench.subjects().starts_with("Last, #42 Main, Topic"));
}
