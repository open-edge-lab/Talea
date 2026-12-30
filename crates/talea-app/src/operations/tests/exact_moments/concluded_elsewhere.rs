//! Un'operazione in pausa che dal terminale viene conclusa un attimo prima che lo faccia Talea.

use serde_json::json;
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Step};
use talea_testkit::TestRepository;

use super::{Elsewhere, Find, Moment};
use crate::operations::tests::bench::{
    Bench, conflicts, done, merge_topic as merge, side, with_conflict,
};

/// Il comando con cui la conclude Talea.
const CONCLUDING: Find = |names| {
    let commands = ["merge", "cherry-pick", "revert"];
    names.iter().position(|name| commands.contains(name))
};

fn concluding() -> Moment<'static> {
    Moment {
        operation: "paused.continue",
        input: json!({}),
        step: Step::Changing,
        find: CONCLUDING,
    }
}

/// Resta solo da concluderla: il conflitto è risolto.
async fn resolved(operation: &str) -> Bench {
    let clashing = || -> TestRepository {
        let test = with_conflict();
        test.write("shared.txt", "MAIN AGAIN\nb\nc\nd\ne\nf\ng\nh\n");
        test.commit("Main again");
        test
    };
    let bench = Bench::new(clashing()).await;
    let commit = |name: &str| {
        let commit = bench.test.git(&["rev-parse", name]);
        json!({ "commit": commit, "localChanges": "keep" })
    };
    let input = match operation {
        "merge.start" => merge("keep"),
        "commit.cherry_pick" => commit("topic"),
        _ => commit("main~1"),
    };
    assert_eq!(bench.call(operation, input).await, conflicts());
    bench.call("conflict.choose", side("theirs")).await;
    bench
}

/// Il commit del terminale è l'operazione stessa, ma con le parole dell'utente, al posto del titolo proposto o sotto:
/// Annulla le farebbe sparire.
#[tokio::test]
async fn words_written_in_the_terminal_are_not_undone() {
    for operation in ["merge.start", "commit.cherry_pick", "commit.revert"] {
        for keeps_title in [false, true] {
            let (bench, twin) = (resolved(operation).await, resolved(operation).await);
            let proposed = bench.text(".git/MERGE_MSG").unwrap();
            let title = proposed.lines().next().filter(|_| keeps_title);
            let message = [title.unwrap_or_default(), "Words of mine"].join("\n\n");
            let committing = Elsewhere::of(&bench)
                .does(move |here| here.git(&["commit", "--quiet", "--message", &message]));
            let outcome = concluding().with(&bench, &twin, committing).await;
            assert_eq!(outcome, Ok(done(false)), "{operation}");
            let undone = bench.try_call("undo.last", json!({})).await;
            assert_eq!(undone, Err(ErrorCode::NothingToUndo), "{operation}");
            let said = bench.test.git(&["log", "-1", "--format=%B"]);
            assert!(said.ends_with("Words of mine"), "{said}");
        }
    }
}

/// Lo ha concluso Talea, e non lo è venuta a sapere: si annulla come sempre.
#[tokio::test]
async fn an_answer_that_never_came_does_not_stop_undo() {
    for operation in ["merge.start", "commit.cherry_pick", "commit.revert"] {
        let (bench, twin) = (resolved(operation).await, resolved(operation).await);
        let subjects = bench.subjects();
        let outcome = concluding().with(&bench, &twin, Fault::LoseAnswer).await;
        assert_eq!(outcome, Ok(done(false)), "{operation}");
        assert_ne!(bench.subjects(), subjects, "{operation}");
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.subjects(), subjects, "{operation}");
    }
}
