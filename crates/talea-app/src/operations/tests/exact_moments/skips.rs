//! Un file messo in stage dal terminale proprio mentre un'operazione in pausa va oltre un commit. Non c'entra con
//! nessuno dei commit che arrivano: resta dov'è.

use serde_json::{Value, json};
use talea_git::faults::{Fault, Step};

use super::{Elsewhere, Find, Moment};
use crate::operations::tests::bench::{
    Bench, blocked, conflicts, done, rebase_topic as rebase, with_conflict,
};

/// Il comando con cui si comincia ad andare oltre: prima si sono già tolti i file del commit.
const GOING_PAST: Find = |names| {
    let commands = ["rebase", "cherry-pick", "revert", "update-ref"];
    names.iter().position(|name| commands.contains(name))
};

fn staging(bench: &Bench) -> Fault {
    Elsewhere::of(bench).does(|here| {
        here.write("later.txt", "later\n");
        here.git(&["add", "later.txt"]);
    })
}

fn going_past(operation: &'static str) -> Moment<'static> {
    Moment {
        operation,
        input: json!({}),
        step: Step::Changing,
        find: GOING_PAST,
    }
}

fn staged(bench: &Bench) -> String {
    bench
        .test
        .git(&["diff", "--cached", "--name-only", "--diff-filter=A"])
}

/// Ferma su un conflitto, con un altro commit che verrà dopo.
async fn stopped(operation: &str) -> Bench {
    let test = with_conflict();
    test.write("shared.txt", "MAIN AGAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Main again");
    let commit = |name: &str| {
        let commit = test.git(&["rev-parse", name]);
        json!({ "commit": commit, "localChanges": "keep" })
    };
    let input = match operation {
        "rebase.start" => rebase("keep"),
        "commit.cherry_pick" => commit("topic"),
        _ => commit("main~1"),
    };
    let bench = Bench::new(test).await;
    assert_eq!(bench.call(operation, input).await, conflicts());
    bench
}

#[tokio::test]
async fn a_file_staged_while_skipping_a_copy_stays_there() {
    for operation in ["commit.cherry_pick", "commit.revert"] {
        let (bench, twin) = (stopped(operation).await, stopped(operation).await);
        let subjects = bench.subjects();
        let skipping = going_past("paused.skip");
        let outcome = skipping.with(&bench, &twin, staging(&bench)).await;
        assert_eq!(outcome, Ok(json!({ "kind": "unchanged" })), "{operation}");
        assert_eq!(staged(&bench), "later.txt", "{operation}");
        assert_eq!(bench.text("later.txt").as_deref(), Some("later\n"));
        assert_eq!(bench.status().await["paused"], Value::Null);
        assert_eq!(bench.subjects(), subjects);
    }
}

/// Un rebase con qualcosa in stage non va avanti. Tolto quello, sì.
#[tokio::test]
async fn a_file_staged_while_skipping_stops_a_rebase() {
    let (bench, twin) = (stopped("rebase.start").await, stopped("rebase.start").await);
    let (before, shown) = (bench.status().await, bench.text("shared.txt"));
    let skipping = going_past("paused.skip");
    let outcome = skipping.with(&bench, &twin, staging(&bench)).await;
    assert_eq!(outcome, Ok(blocked(&["later.txt"])));
    let after = bench.status().await;
    assert_eq!(after["paused"], before["paused"]);
    assert_eq!(after["conflicted"], before["conflicted"]);
    assert_eq!(bench.text("shared.txt"), shown);
    assert_eq!(staged(&bench), "later.txt");

    bench.test.git(&["rm", "--quiet", "--cached", "later.txt"]);
    assert_eq!(bench.call("paused.skip", json!({})).await, conflicts());
    assert_eq!(bench.call("paused.skip", json!({})).await, done(false));
    assert_eq!(bench.subjects(), "Topic, Second, First commit");
    assert_eq!(bench.text("later.txt").as_deref(), Some("later\n"));
}

/// In una serie il commit saltato è già dimenticato: si riparte dal prossimo.
#[tokio::test]
async fn a_file_staged_while_skipping_stops_a_series() {
    let series = async || {
        let test = with_conflict();
        test.git(&["switch", "--quiet", "topic"]);
        test.write("next.txt", "next\n");
        test.commit("Next");
        test.git(&["switch", "--quiet", "main"]);
        let bench = Bench::new(test).await;
        bench.terminal(&["cherry-pick", "topic~1", "topic"]);
        bench
    };
    let (bench, twin) = (series().await, series().await);
    let skipping = going_past("paused.skip");
    let outcome = skipping.with(&bench, &twin, staging(&bench)).await;
    assert_eq!(outcome, Ok(blocked(&["later.txt"])));
    assert_eq!(staged(&bench), "later.txt");
    assert_eq!(bench.status().await["paused"]["kind"], "cherry_pick");

    bench.test.git(&["rm", "--quiet", "--cached", "later.txt"]);
    assert_eq!(bench.call("paused.skip", json!({})).await, done(false));
    assert_eq!(bench.subjects(), "Next, Main, Second, First commit");
    assert_eq!(bench.text("later.txt").as_deref(), Some("later\n"));
}

/// Il rebase aspetta che si corregga un commit, e si va avanti senza correggere nulla. Riprovando, quel file ne fa
/// parte: adesso l'utente sa che c'è.
#[tokio::test]
async fn a_file_staged_while_going_on_waits_for_a_choice() {
    let correcting = async || {
        let bench = Bench::new(with_conflict()).await;
        let editor = "sequence.editor=sed -i -e '1s/^pick/edit/'";
        bench.terminal(&["-c", editor, "rebase", "--interactive", "HEAD~1"]);
        bench
    };
    let (bench, twin) = (correcting().await, correcting().await);
    let subjects = bench.subjects();
    let going_on = going_past("paused.continue");
    let outcome = going_on.with(&bench, &twin, staging(&bench)).await;
    assert_eq!(outcome, Ok(blocked(&["later.txt"])));
    assert_eq!(staged(&bench), "later.txt");
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.subjects(), subjects);
    assert_eq!(bench.test.git(&["show", "HEAD:later.txt"]), "later");
}
