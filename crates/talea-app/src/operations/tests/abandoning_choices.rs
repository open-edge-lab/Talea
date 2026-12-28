//! Ciò che si è scritto nei file in conflitto, quando poi si abbandona l'operazione.

use serde_json::json;

use super::abandoning::every_operation;
use super::abandoning_work::with_a_clean_file;
use super::bench::{Bench, abandoned, abandoned_with_choices, conflicts, merge_topic as merge};

/// Scegliere una delle due versioni si rifà in un attimo. Ciò che si è scritto a mano no, e resta in uno stash.
#[tokio::test]
async fn only_what_was_written_on_a_conflict_is_kept() {
    for index in 0..3 {
        for written in [None, Some("corrected again\n")] {
            for is_resolved in [true, false] {
                let test = with_a_clean_file();
                let (operation, input) = every_operation(&test)[index].clone();
                let bench = Bench::new(test).await;
                let before = bench.picture();
                assert_eq!(bench.call(operation, input).await, conflicts());
                if is_resolved {
                    let choice = json!({ "path": "shared.txt", "side": "theirs" });
                    bench.call("conflict.choose", choice).await;
                }
                if let Some(written) = written {
                    bench.test.write("shared.txt", written);
                }
                let outcome = bench.call("paused.abort", json!({})).await;
                let case = format!("{operation}, {written:?}, {is_resolved}");
                if let Some(written) = written {
                    assert_eq!(outcome, abandoned_with_choices(false), "{case}");
                    assert_eq!(bench.taken_from_stash("shared.txt"), written.trim_end());
                } else {
                    assert_eq!(outcome, abandoned(false), "{case}");
                }
                assert_eq!(bench.picture(), before, "{case}");
            }
        }
    }
}

/// Riaperto, un conflitto mostra le stesse versioni con altri nomi accanto ai segni: non le ha scritte l'utente.
#[tokio::test]
async fn a_reopened_conflict_was_not_written_by_hand() {
    let bench = Bench::new(with_a_clean_file()).await;
    let before = bench.picture();
    bench.call("merge.start", merge("keep")).await;
    let shown = bench.text("shared.txt");
    let path = json!({ "path": "shared.txt" });
    let choice = json!({ "path": "shared.txt", "side": "theirs" });
    bench.call("conflict.choose", choice).await;
    bench.call("conflict.reopen", path).await;
    assert_ne!(bench.text("shared.txt"), shown);
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
    assert_eq!(bench.picture(), before);
}
