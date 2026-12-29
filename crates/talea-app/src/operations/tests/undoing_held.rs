//! Annulla mentre un altro programma tiene aperto un file che l'utente non ha toccato, ma che tornando indietro cambia.
//!
//! Git dice di sì anche se non l'ha sostituito, e Talea se ne accorge solo dopo: fino ad allora non deve aver eliminato
//! né lo stash né il branch, o le modifiche dell'utente non le ritroverebbe più nessuno.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, done, rebase_topic as rebase, with_topic, with_two_stories};

/// Anche `README.md` è diverso in `topic`.
fn with_another_readme() -> TestRepository {
    let test = with_topic();
    test.git(&["switch", "--quiet", "topic"]);
    test.write("README.md", "topic\n");
    test.commit("Topic again");
    test.git(&["switch", "--quiet", "main"]);
    test
}

/// Modifiche dell'utente. Le prime si scontrano con `topic`, e restano nello stash.
const CHANGES: [(Option<&str>, bool); 3] = [
    (Some("MINE\nb\nc\nd\ne\nf\ng\nh\n"), true),
    (Some("a\nb\nc\nd\ne\nf\ng\nMINE\n"), false),
    (None, false),
];

/// Finché il file è occupato non cambia nulla, stash compreso. Poi si torna indietro per davvero.
async fn undone_once_released(
    test: TestRepository,
    (operation, input): (&str, Value),
    held: &str,
    is_work_stashed: bool,
) {
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let outcome = bench.call(operation, input).await;
    assert_eq!(outcome, done(is_work_stashed), "{operation}");
    let holding = bench.hold(held);
    let refused = bench.refused("undo.last", json!({})).await;
    assert_eq!(refused, ErrorCode::FileNotWritable, "{operation} {held}");
    drop(holding);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before, "{operation} {held}");
}

#[tokio::test]
async fn a_new_branch_stays_until_its_files_can_change() {
    for (mine, is_work_stashed) in CHANGES {
        for held in ["README.md", "topic.txt"] {
            let test = with_another_readme();
            let start = test.git(&["rev-parse", "topic"]);
            if let Some(mine) = mine {
                test.write("shared.txt", mine);
            }
            let input = json!({ "name": "fresh", "start": start, "switch": "put_aside" });
            let creating = ("branch.create", input);
            undone_once_released(test, creating, held, is_work_stashed).await;
        }
    }
}

#[tokio::test]
async fn a_switch_is_undone_with_its_stash() {
    for (mine, is_work_stashed) in CHANGES {
        for held in ["README.md", "topic.txt"] {
            let test = with_another_readme();
            if let Some(mine) = mine {
                test.write("shared.txt", mine);
            }
            let input = json!({ "name": "topic", "localChanges": "put_aside" });
            let switching = ("branch.switch", input);
            undone_once_released(test, switching, held, is_work_stashed).await;
        }
    }
}

/// Il rebase ha spostato anche `middle`: deve tornare indietro insieme agli altri, o per niente.
#[tokio::test]
async fn a_rebase_moves_every_branch_back_or_none() {
    for (mine, is_work_stashed) in CHANGES {
        let test = with_two_stories();
        test.git(&["branch", "middle"]);
        test.write("top.txt", "top\n");
        test.commit("Top");
        test.git(&["config", "rebase.updateRefs", "true"]);
        if let Some(mine) = mine {
            test.write("shared.txt", mine);
        }
        let rebasing = ("rebase.start", rebase("put_aside"));
        undone_once_released(test, rebasing, "topic.txt", is_work_stashed).await;
    }
}
