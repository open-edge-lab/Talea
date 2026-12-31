//! Conflitti risolti con un testo composto dall'utente: `conflict.read` e `conflict.write`.

mod interfered;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Faults, Step};
use talea_testkit::TestRepository;

use super::bench::{
    Bench, conflicts, done, merge_topic as merge, rebase_topic, side, with_conflict,
};
use super::pulling::{lines, team};

const NAME: &str = "shared.txt";
/// Ciò che viene unendo `with_conflict`, se si prendono tutte e due le righe.
const BOTH: &str = "MAIN\nTOPIC\nb\nc\nd\ne\nf\ng\nh\n";

/// Il file come lo compone l'interfaccia: dove le due versioni si scontrano, le righe di queste parti in quest'ordine.
pub fn compose(read: &Value, sides: &[&str]) -> String {
    assert_eq!(read["kind"], "text", "{read}");
    let mut text = String::new();
    for part in read["parts"].as_array().unwrap() {
        let chosen = if part["kind"] == "clash" {
            sides.iter().map(|side| &part[side]).collect()
        } else {
            vec![&part["lines"]]
        };
        let lines = chosen
            .into_iter()
            .flat_map(|lines| lines.as_array().unwrap());
        text.extend(lines.map(|line| line.as_str().unwrap()));
    }
    text
}

fn writing(read: &Value, text: &str) -> Value {
    json!({ "path": NAME, "text": text, "version": read["version"] })
}

async fn read(bench: &Bench) -> Value {
    bench.call("conflict.read", json!({ "path": NAME })).await
}

async fn merging(test: TestRepository) -> Bench {
    let bench = Bench::new(test).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    bench
}

#[tokio::test]
async fn both_sides_can_stay_in_a_merge() {
    let bench = merging(with_conflict()).await;
    let seen = read(&bench).await;
    assert_eq!(seen["isWrittenByHand"], false);
    let text = compose(&seen, &["ours", "theirs"]);
    assert_eq!(text, BOTH);
    bench
        .there_and_back("conflict.write", writing(&seen, &text))
        .await;

    // Annullando il file è tornato com'era, e ciò che si era visto vale ancora.
    bench.call("conflict.write", writing(&seen, &text)).await;
    assert_eq!(bench.text(NAME).as_deref(), Some(BOTH));
    let status = bench.status().await;
    assert_eq!(status["conflicted"], json!([]));
    assert_eq!(status["resolved"][0]["resolution"], "edited");
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(
        bench.test.git(&["show", "HEAD:shared.txt"]),
        BOTH.trim_end()
    );
    assert_eq!(
        bench
            .test
            .git(&["log", "-1", "--format=%P"])
            .split(' ')
            .count(),
        2
    );
}

/// Un file già risolto si riapre dall'interfaccia, e si ricompone partendo dalle stesse versioni.
#[tokio::test]
async fn a_resolved_file_can_be_composed_again() {
    let bench = merging(with_conflict()).await;
    bench.call("conflict.choose", side("theirs")).await;
    let seen = read(&bench).await;
    assert_eq!(seen["isWrittenByHand"], false, "Talea wrote it");
    let text = compose(&seen, &["theirs", "ours"]);
    bench
        .there_and_back("conflict.write", writing(&seen, &text))
        .await;
    bench.call("conflict.write", writing(&seen, &text)).await;
    let seen = read(&bench).await;
    assert_eq!(seen["isWrittenByHand"], true, "it is the work of the user");
    let again = compose(&seen, &["ours"]);
    bench
        .there_and_back("conflict.write", writing(&seen, &again))
        .await;
}

/// Ciò che era stato corretto con un editor si sostituisce solo sapendolo, e Annulla lo rimette.
#[tokio::test]
async fn corrections_made_by_hand_come_back() {
    let bench = merging(with_conflict()).await;
    bench.test.write(NAME, "by hand\n");
    let seen = read(&bench).await;
    assert_eq!(seen["isWrittenByHand"], true);
    bench
        .there_and_back("conflict.write", writing(&seen, BOTH))
        .await;
    assert_eq!(bench.text(NAME).as_deref(), Some("by hand\n"));
}

/// Fra ciò che si vede e il salvataggio passa del tempo: se intanto è cambiato qualcosa non si scrive nulla.
#[tokio::test]
async fn what_changed_in_the_meantime_is_not_replaced() {
    let bench = merging(with_conflict()).await;
    let seen = read(&bench).await;
    bench.test.write(NAME, "typed just now\n");
    let input = writing(&seen, BOTH);
    assert_eq!(
        bench.refused("conflict.write", input.clone()).await,
        ErrorCode::FilesChanged
    );
    bench.terminal(&["merge", "--abort"]);
    assert_eq!(
        bench.refused("conflict.write", input.clone()).await,
        ErrorCode::FilesChanged
    );
    // Un altro conflitto, sullo stesso file.
    bench.test.write(NAME, "MAIN AGAIN\nb\nc\nd\ne\nf\ng\nh\n");
    bench.test.commit("Main again");
    bench.call("merge.start", merge("keep")).await;
    assert_eq!(
        bench.refused("conflict.write", input).await,
        ErrorCode::FilesChanged
    );
}

/// Nella cartella le righe vanno a capo come vuole l'utente, nei commit come sempre. Chi scrive non se ne accorge.
#[tokio::test]
async fn lines_end_as_they_should() {
    let test = with_conflict();
    test.git(&["config", "core.autocrlf", "true"]);
    test.git(&["reset", "--quiet", "--hard"]);
    let bench = merging(test).await;
    let seen = read(&bench).await;
    assert_eq!(seen["isWrittenByHand"], false);
    let composed = compose(&seen, &["ours", "theirs"]);
    assert_eq!(
        (composed.as_str(), &seen["lineEnding"]),
        (BOTH, &json!("lf"))
    );
    bench
        .call("conflict.write", writing(&seen, &composed))
        .await;
    assert_eq!(bench.text(NAME).unwrap(), BOTH.replace('\n', "\r\n"));
    assert_eq!(bench.test.git(&["show", ":shared.txt"]), BOTH.trim_end());
    assert_eq!(bench.test.git(&["diff", "--name-only"]), "");
}

#[tokio::test]
async fn an_old_encoding_stays() {
    let write = |test: &TestRepository, line: &[u8]| {
        std::fs::write(test.work_tree().join(NAME), [line, b"b\n"].concat()).unwrap();
    };
    let test = TestRepository::with_commit();
    write(&test, b"perch\xe9\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    write(&test, b"perch\xe9 no\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    write(&test, b"perch\xe9 s\xec\n");
    test.commit("Main");
    let bench = merging(test).await;
    let seen = read(&bench).await;
    assert_eq!(seen["encoding"], "windows-1252");
    let composed = compose(&seen, &["ours"]).replace("sì", "sì, 5 €");
    let refused = bench.refused("conflict.write", writing(&seen, "→\n")).await;
    assert_eq!(refused, ErrorCode::CharacterNotAllowed);
    bench
        .call("conflict.write", writing(&seen, &composed))
        .await;
    assert_eq!(
        bench.test.read(NAME).unwrap(),
        b"perch\xe9 s\xec, 5 \x80\nb\n"
    );
}

/// Di uno eliminato da una parte non ci sono righe da scegliere.
#[tokio::test]
async fn a_deleted_file_is_not_composed() {
    let test = with_conflict();
    test.git(&["rm", "--quiet", NAME]);
    test.git(&["commit", "--quiet", "--message", "Drop"]);
    let bench = merging(test).await;
    let whole = json!({
        "kind": "whole",
        "reason": "removed",
        "conflict": "deleted_by_us",
        "isWrittenByHand": false,
    });
    let seen = read(&bench).await;
    assert_eq!(seen, whole);
    let input = json!({ "path": NAME, "text": "a\n", "version": "" });
    assert_eq!(
        bench.refused("conflict.write", input).await,
        ErrorCode::FilesChanged
    );
}

/// Se due versioni sono diverse in migliaia di punti, il modo in cui git le confronta unendo due commit può metterci
/// minuti. Dopo un po' se ne usa un altro.
#[tokio::test]
async fn a_slow_comparison_does_not_stop_anybody() {
    let slow = |command: &'static str, reached: Vec<&str>| {
        let position = reached.iter().position(|name| *name == command);
        Faults::at(Step::Reading, position.unwrap(), Fault::TakeTooLong)
    };
    let bench = merging(with_conflict()).await;
    let count = Faults::default();
    let seen = count.during(read(&bench)).await.unwrap();
    let faults = slow("diff", count.reached(Step::Reading));
    assert_eq!(faults.during(read(&bench)).await.unwrap(), seen);
    assert!(faults.has_happened());

    let count = Faults::default();
    let choosing = async || bench.call("conflict.choose", side("theirs")).await;
    count.during(choosing()).await.unwrap();
    let chosen = bench.text(NAME);
    bench.call("undo.last", json!({})).await;
    // Alle versioni di git meno recenti non si può dire come confrontarle: usano già l'altro.
    let log = bench.call("commands.read", json!({ "after": 0 })).await;
    let is_told = |command: &Value| {
        let arguments = command["arguments"].to_string();
        arguments.starts_with("[\"merge-file\"") && arguments.contains("histogram")
    };
    if !log["commands"].as_array().unwrap().iter().any(is_told) {
        return;
    }
    let faults = slow("merge-file", count.reached(Step::Reading));
    faults.during(choosing()).await.unwrap();
    assert!(faults.has_happened());
    assert_eq!(bench.text(NAME), chosen);
}

/// Un permesso cambiato da una parte sola vale, come quando git unisce da sé.
#[tokio::test]
async fn the_permission_changed_by_one_side_stays() {
    let test = with_conflict();
    test.git(&["switch", "--quiet", "topic"]);
    test.git(&["update-index", "--chmod=+x", NAME]);
    test.git(&["commit", "--quiet", "--message", "Executable"]);
    test.git(&["reset", "--quiet", "--hard"]);
    test.git(&["switch", "--quiet", "main"]);
    let bench = merging(test).await;
    let seen = read(&bench).await;
    bench.call("conflict.write", writing(&seen, BOTH)).await;
    let staged = bench.test.git(&["ls-files", "--stage", NAME]);
    assert!(staged.starts_with("100755"), "{staged}");
}

#[tokio::test]
async fn a_rebase_goes_on_with_the_composed_text() {
    let bench = Bench::new(with_conflict()).await;
    let outcome = bench.call("rebase.start", rebase_topic("keep")).await;
    assert_eq!(outcome, conflicts());
    let seen = read(&bench).await;
    // In un rebase la parte corrente è quella su cui si riparte.
    let text = compose(&seen, &["theirs", "ours"]);
    assert_eq!(text, BOTH);
    bench.call("conflict.write", writing(&seen, &text)).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.subjects(), "Main, Topic, Second, First commit");
    assert_eq!(bench.text(NAME).as_deref(), Some(BOTH));
}

/// Le modifiche che tornano dopo un pull, dove un collega ha cambiato le stesse righe.
#[tokio::test]
async fn changes_come_back_after_a_pull_as_composed() {
    let team = team().await;
    team.colleague_sends(NAME, &lines(&[(3, "THEIRS")]));
    let bench = &team.bench;
    bench
        .test
        .write(NAME, &lines(&[(3, "MINE"), (9, "MINE TOO")]));
    assert_eq!(team.pull("merge").await, conflicts());
    let seen = read(bench).await;
    let text = compose(&seen, &["ours", "theirs"]);
    assert_eq!(text, lines(&[(3, "THEIRS\nMINE"), (9, "MINE TOO")]));
    bench
        .there_and_back("conflict.write", writing(&seen, &text))
        .await;
    bench.call("conflict.write", writing(&seen, &text)).await;
    let finished = bench.call("paused.continue", json!({})).await;
    assert_eq!(finished["kind"], "done", "{finished}");
    assert_eq!(bench.text(NAME).unwrap(), text);
    assert_eq!(bench.stashes(), 0);
    assert_eq!(bench.test.git(&["status", "--porcelain"]), " M shared.txt");
}
