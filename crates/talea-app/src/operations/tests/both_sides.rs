//! Scegliendo una versione, ciò che le due parti hanno cambiato senza scontrarsi resta di tutte e due.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::abandoning::every_operation;
use super::bench::{Bench, abandoned, conflicts, done, merge_topic as merge, side};

/// Dodici righe: le due parti cambiano la prima, e ognuna un'altra per conto suo.
fn text(first: &str, of_main: &str, of_topic: &str) -> String {
    let line = |number: usize| match number {
        1 => format!("{first}\n"),
        6 => format!("{of_main}\n"),
        12 => format!("{of_topic}\n"),
        _ => format!("line {number}\n"),
    };
    (1..=12).map(line).collect()
}

fn with_changes_apart() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("shared.txt", &text("a", "b", "c"));
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", &text("TOPIC", "b", "TOPIC ALONE"));
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", &text("MAIN", "MAIN ALONE", "c"));
    test.commit("Main");
    test
}

async fn resolutions(bench: &Bench) -> Value {
    bench.status().await["resolved"].clone()
}

#[tokio::test]
async fn what_does_not_clash_stays() {
    for index in 0..3 {
        for chosen in ["ours", "theirs"] {
            let test = with_changes_apart();
            let (operation, input) = every_operation(&test)[index].clone();
            // In un rebase la versione corrente è quella su cui si riparte.
            let is_main = (chosen == "ours") != (operation == "rebase.start");
            let first = if is_main { "MAIN" } else { "TOPIC" };
            let case = format!("{operation}, {chosen}");
            let bench = Bench::new(test).await;
            assert_eq!(bench.call(operation, input).await, conflicts(), "{case}");
            bench.call("conflict.choose", side(chosen)).await;

            // È una scelta, non qualcosa di scritto a mano: anche dopo aver riaperto Talea.
            let expected = json!([{ "path": "shared.txt", "resolution": chosen }]);
            assert_eq!(resolutions(&bench).await, expected, "{case}");
            let bench = bench.restarted().await;
            assert_eq!(resolutions(&bench).await, expected, "{case}");

            assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
            let whole = text(first, "MAIN ALONE", "TOPIC ALONE");
            assert_eq!(bench.text("shared.txt").as_deref(), Some(&*whole), "{case}");
            assert_eq!(bench.test.git(&["status", "--porcelain"]), "", "{case}");
        }
    }
}

/// Una versione scelta si sceglie di nuovo in un attimo: abbandonando non resta nessuno stash.
#[tokio::test]
async fn a_choice_is_not_kept_in_a_stash() {
    for index in 0..3 {
        let test = with_changes_apart();
        let (operation, input) = every_operation(&test)[index].clone();
        let bench = Bench::new(test).await;
        let before = bench.picture();
        bench.call(operation, input).await;
        bench.call("conflict.choose", side("theirs")).await;
        let bench = bench.restarted().await;
        let outcome = bench.call("paused.abort", json!({})).await;
        assert_eq!(outcome, abandoned(false), "{operation}");
        assert_eq!(bench.picture(), before, "{operation}");
        assert_eq!(bench.stashes(), 0, "{operation}");
    }
}

/// Chi ha preparato il repository può chiedere di non unire un file riga per riga: allora si sceglie per intero.
#[tokio::test]
async fn a_file_that_is_not_merged_by_line_is_chosen_whole() {
    let test = with_changes_apart();
    test.write(".gitattributes", "shared.txt -merge\n");
    test.commit("Never merge it");
    let bench = Bench::new(test).await;
    bench.call("merge.start", merge("keep")).await;
    bench.call("conflict.choose", side("theirs")).await;
    let whole = text("TOPIC", "b", "TOPIC ALONE");
    assert_eq!(bench.text("shared.txt").unwrap(), whole);
}

/// Chi cambia idea ritrova i segni, e poi l'altra versione.
#[tokio::test]
async fn the_other_side_can_still_be_chosen() {
    let bench = Bench::new(with_changes_apart()).await;
    bench.call("merge.start", merge("keep")).await;
    for (chosen, first) in [("ours", "MAIN"), ("theirs", "TOPIC"), ("ours", "MAIN")] {
        bench.call("conflict.choose", side(chosen)).await;
        let whole = text(first, "MAIN ALONE", "TOPIC ALONE");
        assert_eq!(bench.text("shared.txt").unwrap(), whole);
    }
    bench.call("undo.last", json!({})).await;
    let whole = text("TOPIC", "MAIN ALONE", "TOPIC ALONE");
    assert_eq!(bench.text("shared.txt").unwrap(), whole);
}
