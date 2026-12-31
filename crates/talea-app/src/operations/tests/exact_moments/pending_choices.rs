//! Qualcun altro usa lo stage mentre Talea cambia un file in conflitto. Il file c'è sempre, e se Talea rinuncia è
//! quello di prima.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Step};
use talea_testkit::TestRepository;

use super::Moment;
use super::commit_under_way::{PendingCommit, TOO_LATE};
use crate::operations::tests::bench::Bench;
use crate::operations::tests::composed::compose;
use crate::operations::tests::pulling::choosing::{choice, clash};

const NAME: &str = "README.md";
const BY_HAND: &str = "by hand\n";

/// Un'unione ferma su `README.md`.
fn merging() -> TestRepository {
    let test = TestRepository::with_commit();
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write(NAME, "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write(NAME, "main\n");
    test.commit("Main");
    test.git_expecting_failure(&["merge", "--quiet", "topic"]);
    test
}

/// Ogni modo di cambiare un file in conflitto. Alcuni hanno senso solo se è già risolto.
const CHOICES: [&str; 5] = [
    "conflict.choose",
    "conflict.write",
    "conflict.resolve",
    "conflict.reopen",
    "undo.last",
];

/// Anche `stage.files`, che di un file in conflitto non guarda quali versioni ha: lo prende com'è.
fn every_way() -> impl Iterator<Item = &'static str> {
    CHOICES.into_iter().chain(["stage.files"])
}

/// Il repository com'è un attimo prima della scelta, e ciò che l'operazione riceve.
async fn ready(operation: &str) -> (Bench, Value) {
    let bench = Bench::new(merging()).await;
    let file = json!({ "path": NAME });
    bench.test.write(NAME, BY_HAND);
    if ["conflict.reopen", "undo.last"].contains(&operation) {
        let ours = json!({ "path": NAME, "side": "ours" });
        bench.call("conflict.choose", ours).await;
    }
    let input = match operation {
        "conflict.choose" => json!({ "path": NAME, "side": "theirs" }),
        "conflict.write" => {
            let seen = bench.call("conflict.read", file).await;
            let text = compose(&seen, &["ours", "theirs"]);
            json!({ "path": NAME, "text": text, "version": seen["version"] })
        }
        "undo.last" => json!({}),
        "stage.files" => json!({ "files": [NAME] }),
        _ => file,
    };
    (bench, input)
}

/// L'hook registra ciò che vede nella cartella: se il file mancasse un attimo, il commit lo eliminerebbe per tutti.
#[tokio::test]
async fn a_hook_never_misses_a_file_in_conflict() {
    for operation in every_way() {
        let (bench, input) = ready(operation).await;
        let content = bench.text(NAME).unwrap();
        let commit = PendingCommit::start(&bench, "pre-commit", &["--all"]).await;
        let ending = commit.end_after(|| true, TOO_LATE);
        let outcome = bench.try_call(operation, input).await;
        ending.join().unwrap();
        // Con il PC carico il commit può finire prima che Talea si stanchi di aspettare.
        let refusals = [
            ErrorCode::RepositoryBusy,
            ErrorCode::FilesChanged,
            ErrorCode::UndoNotPossible,
            ErrorCode::NothingToUndo,
        ];
        let is_refused = outcome.as_ref().is_err_and(|code| refusals.contains(code));
        assert!(is_refused, "{operation}: {outcome:?}");
        assert!(!bench.test.parent().join("missing").exists(), "{operation}");
        let committed = bench.test.git(&["show", "HEAD:README.md"]);
        assert_eq!(committed, content.trim_end(), "{operation}");
        assert_eq!(bench.text(NAME).unwrap(), content, "{operation}");
    }
}

/// Il commit comincia un attimo prima che Talea avvii il suo comando, e alla fine registra ciò che vede nella cartella: è
/// il file di prima, che Talea non ha toccato.
#[tokio::test]
async fn a_commit_that_begins_right_then_finds_the_file_of_before() {
    for operation in every_way() {
        let (bench, input) = ready(operation).await;
        let before = bench.text(NAME).unwrap();
        let commit = PendingCommit::prepare(&bench, "pre-commit", &["--all"]);
        let waiting = bench.test.parent().join("waiting");
        let (sender, begun) = std::sync::mpsc::channel();
        let beginning = Fault::Meanwhile(Box::new(move || {
            let commit = commit.begin();
            while !waiting.exists() {
                std::thread::sleep(Duration::from_millis(5));
            }
            sender.send(commit.end_after(|| true, TOO_LATE)).unwrap();
        }));
        let changing = Moment {
            operation,
            input,
            step: Step::Changing,
            find: |_| None,
        };
        let outcome = changing.at(0, &bench, beginning).await;
        begun.recv().unwrap().join().unwrap();
        let context = format!("{operation}: {outcome:?}");
        assert!(outcome.is_err(), "{context}");
        assert!(!bench.test.parent().join("missing").exists(), "{context}");
        let committed = bench.test.git(&["show", "HEAD:README.md"]);
        assert_eq!(committed, before.trim_end(), "{context}");
        assert_eq!(bench.text(NAME).unwrap(), before, "{context}");
        assert_eq!(bench.test.git(&["status", "--porcelain"]), "", "{context}");
    }
}

/// Lo stage viene occupato dopo che Talea ha guardato, e non si libera più.
#[tokio::test]
async fn nothing_changes_if_the_stage_is_taken_right_then() {
    for operation in every_way() {
        let (bench, input) = ready(operation).await;
        let before = bench.picture();
        let lock = bench.test.work_tree().join(".git/index.lock");
        let taken = lock.clone();
        let taking = Fault::Meanwhile(Box::new(move || std::fs::write(taken, "").unwrap()));
        let changing = Moment {
            operation,
            input,
            step: Step::Changing,
            find: |_| None,
        };
        let outcome = changing.at(0, &bench, taking).await;
        assert_eq!(outcome, Err(ErrorCode::RepositoryBusy), "{operation}");
        std::fs::remove_file(lock).unwrap();
        assert_eq!(bench.picture(), before, "{operation}");
    }
}

/// Quando Talea avvia il suo comando, un altro programma ha già prenotato lo stage: sta per metterci un altro
/// conflitto, come fa un rebase che passa al commit dopo. Non importa quando finisce: resta il suo.
#[tokio::test]
async fn a_change_already_under_way_wins() {
    for operation in CHOICES {
        for delay in [30, 90, 200, 600] {
            let (bench, input) = ready(operation).await;
            let before = bench.text(NAME);
            let coming = another_conflict(&bench);
            let stage = bench.test.work_tree().join(".git/index");
            let (lock, copy) = (stage.with_extension("lock"), stage.with_extension("next"));
            std::fs::rename(coming, &copy).unwrap();
            let beginning = Fault::Meanwhile(Box::new(move || {
                std::fs::rename(copy, &lock).unwrap();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(delay));
                    std::fs::rename(lock, stage).unwrap();
                });
            }));
            let changing = Moment {
                operation,
                input,
                step: Step::Changing,
                find: |_| None,
            };
            let outcome = changing.at(0, &bench, beginning).await;
            let context = format!("{operation}, {delay} ms: {outcome:?}");
            assert_eq!(outcome, Err(ErrorCode::FilesChanged), "{context}");
            let staged = bench.test.git(&["ls-files", "--stage", NAME]);
            assert_eq!(staged.lines().count(), 3, "{context}");
            assert!(staged.contains(&blob(&bench, "next\n")), "{context}");
            assert_eq!(bench.text(NAME), before, "{context}");
        }
    }
}

/// Le mie modifiche tornano dopo un pull, e scelgo una versione. Un editor salva il file un attimo dopo che Talea ci ha
/// scritto: rinunciando, ciò che contiene si deve ritrovare.
#[tokio::test]
async fn a_text_saved_right_after_a_choice_is_kept() {
    const TYPED: &str = "typed just now\n";
    const FILE: &str = "shared.txt";
    let ready = async || {
        let team = clash(false).await;
        assert_eq!(team.pull("merge").await["kind"], "conflicts");
        team
    };
    let moment = || Moment {
        operation: "conflict.choose",
        input: choice(FILE, "theirs"),
        step: Step::Reading,
        find: |names| Some(names.len()),
    };
    let twin = ready().await;
    let steps = moment().position(&twin.bench).await;
    // Gli ultimi, quando il file è già quello scelto.
    for position in steps - 6..steps {
        let team = ready().await;
        let bench = &team.bench;
        let file = bench.test.work_tree().join(FILE);
        let saving = Fault::Meanwhile(Box::new(move || std::fs::write(file, TYPED).unwrap()));
        let outcome = moment().at(position, bench, saving).await;
        let context = format!("{position} of {steps}: {outcome:?}");
        assert_eq!(bench.text(FILE).as_deref(), Some(TYPED), "{context}");
        bench.call("paused.abort", json!({})).await;
        let kept: Vec<_> = (0..bench.stashes())
            .map(|number| {
                bench
                    .test
                    .git(&["show", &format!("stash@{{{number}}}:{FILE}")])
            })
            .collect();
        assert!(
            kept.iter().any(|text| text == TYPED.trim_end()),
            "{context}: {kept:?}"
        );
    }
}

/// Uno stage come quello di adesso, ma con un altro conflitto su `README.md`.
fn another_conflict(bench: &Bench) -> PathBuf {
    let folder = bench.test.parent();
    let stage = folder.join("another");
    std::fs::copy(bench.test.work_tree().join(".git/index"), &stage).unwrap();
    let removal = format!("0 {}\t{NAME}\n", "0".repeat(40));
    let versions = [(1, "base\n"), (2, "next\n"), (3, "last\n")];
    let entries = versions.map(|(version, content)| {
        let object = blob(bench, content);
        format!("100644 {object} {version}\t{NAME}\n")
    });
    let file = folder.join("entries");
    std::fs::write(&file, removal + &entries.concat()).unwrap();
    let mut git = Command::new("git");
    git.args(["update-index", "--index-info"])
        .current_dir(bench.test.work_tree())
        .envs(bench.test.variables())
        .env("GIT_INDEX_FILE", &stage)
        .stdin(std::fs::File::open(file).unwrap());
    assert!(git.status().unwrap().success());
    stage
}

fn blob(bench: &Bench, content: &str) -> String {
    let arguments = ["hash-object", "-w", "--stdin"];
    bench.test.git_reading(&arguments, content)
}
