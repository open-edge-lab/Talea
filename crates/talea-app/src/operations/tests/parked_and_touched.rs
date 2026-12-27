//! Talea ha messo da parte delle modifiche, e intanto l'utente tocca il suo stash dal terminale: mentre lavora un hook,
//! o durante una pausa. `git stash` agisce sul più recente, e l'utente non sa che è questo.

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::bench::{Bench, conflicts, done, merge_topic as merge, side, with_conflict};
use super::meanwhile::{WAIT, call_and_act};
use super::taken_back::{LINES, with_own_files};

const WORK: [&str; 3] = ["both.txt", "mine.txt", "new.txt"];

fn work() -> String {
    format!("{LINES}WORK\n")
}

/// Unisce `topic` mettendo da parte tutto, e intanto dal terminale succede qualcosa. L'hook risponde `code`.
async fn merged_while(code: u8, act: impl FnOnce(&Bench)) -> (Bench, Result<Value, ErrorCode>) {
    let test = with_own_files();
    for name in WORK {
        test.write(name, &work());
    }
    let bench = Bench::new(test).await;
    bench.user_hook("pre-merge-commit", &format!("{WAIT}; exit {code}"));
    let outcome = call_and_act(&bench, "merge.start", merge("put_aside"), || act(&bench)).await;
    (bench, outcome)
}

/// Contenuto di un file nel primo stash, che fosse nuovo o no.
fn stashed(bench: &Bench, name: &str) -> String {
    let place = |commit: &str| format!("{commit}:{name}");
    let places = ["stash@{0}", "stash@{0}^3"].map(place);
    let files = bench
        .test
        .git(&["ls-tree", "-r", "--name-only", "stash@{0}"]);
    let place = &places[usize::from(!files.lines().any(|file| file == name))];
    bench.test.git(&["show", place]) + "\n"
}

#[tokio::test]
async fn work_taken_back_as_it_was_needs_nothing_else() {
    for code in [0, 1] {
        let (bench, outcome) = merged_while(code, |bench| bench.terminal(&["stash", "pop"])).await;
        let outcome = outcome.unwrap();
        if code == 0 {
            assert_eq!(outcome, done(false));
        } else {
            assert_eq!(outcome["kind"], "refused");
        }
        for name in WORK {
            assert_eq!(bench.text(name), Some(work()), "{code}, {name}");
        }
        assert_eq!(bench.stashes(), 0, "{code}");
        let waiting = bench.call("waiting.read", json!({})).await;
        assert_eq!(waiting, Value::Null, "{code}");
    }
}

/// Che ci siano ancora tutte non si può sapere: lo stash torna, e lo si dice.
#[tokio::test]
async fn work_taken_back_and_changed_is_also_in_a_stash() {
    for code in [0, 1] {
        let more = format!("{}MORE\n", work());
        let (bench, outcome) = merged_while(code, |bench| {
            bench.terminal(&["stash", "pop"]);
            bench.test.write("mine.txt", &more);
        })
        .await;
        let expected = if code == 0 {
            Ok(done(true))
        } else {
            Err(ErrorCode::LocalChangesStashed)
        };
        assert_eq!(outcome, expected);
        for (name, content) in [
            ("both.txt", work()),
            ("mine.txt", more),
            ("new.txt", work()),
        ] {
            assert_eq!(bench.text(name), Some(content), "{code}, {name}");
        }
        assert_eq!(bench.stashes(), 1, "{code}");
        assert_eq!(stashed(&bench, "mine.txt"), work(), "{code}");
    }
}

#[tokio::test]
async fn work_removed_by_mistake_comes_back() {
    for command in ["drop", "clear"] {
        for code in [0, 1] {
            let (bench, outcome) =
                merged_while(code, |bench| bench.terminal(&["stash", command])).await;
            assert!(outcome.is_ok(), "{command}, {code}: {outcome:?}");
            for name in WORK {
                assert_eq!(bench.text(name), Some(work()), "{command}, {code}, {name}");
            }
            assert_eq!(bench.stashes(), 0, "{command}, {code}");
        }
    }
}

/// Intanto ha ricominciato a scrivere in uno di quei file: lì le modifiche non possono tornare.
#[tokio::test]
async fn work_removed_by_mistake_is_not_lost_where_there_is_more() {
    for code in [0, 1] {
        let (bench, outcome) = merged_while(code, |bench| {
            bench.terminal(&["stash", "drop"]);
            bench.test.write("mine.txt", "again\n");
        })
        .await;
        let expected = if code == 0 {
            Ok(done(true))
        } else {
            Err(ErrorCode::LocalChangesStashed)
        };
        assert_eq!(outcome, expected);
        assert_eq!(bench.text("mine.txt").as_deref(), Some("again\n"), "{code}");
        assert_eq!(bench.stashes(), 1, "{code}");
        for name in WORK {
            assert_eq!(stashed(&bench, name), work(), "{code}, {name}");
        }
    }
}

/// Lo stesso durante una pausa. Se invece lo elimina da Talea, che gli mostra quale è, non torna.
#[tokio::test]
async fn work_removed_during_a_pause_comes_back() {
    for is_from_talea in [false, true] {
        let test = with_conflict();
        test.write("mine.txt", "WORK\n");
        let bench = Bench::new(test).await;
        let paused = bench.call("merge.start", merge("put_aside")).await;
        assert_eq!(paused, conflicts());
        let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
        if is_from_talea {
            bench.call("stash.drop", json!({ "stash": stash })).await;
        } else {
            bench.terminal(&["stash", "drop"]);
        }
        bench.call("conflict.choose", side("theirs")).await;
        assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
        let expected = (!is_from_talea).then(|| "WORK\n".to_owned());
        assert_eq!(bench.text("mine.txt"), expected);
        assert_eq!(bench.stashes(), 0);
    }
}
