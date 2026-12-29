//! File fuori da uno sparse checkout, che però sono sul disco con delle modifiche. Riprendendo uno stash git a volte li
//! registra soltanto in stage, a volte nemmeno lì, e risponde che è andata bene.

use serde_json::json;
use talea_testkit::TestRepository;

use super::{Team, lines, undo};
use crate::operations::tests::bench::{Bench, done};

const INSIDE: &str = "in/file.txt";
const OUTSIDE: &str = "out/file.txt";
const ABSENT: &str = "out/absent.txt";

/// Chi scrive ha sul disco solo la cartella `in`.
async fn team() -> Team {
    let test = TestRepository::with_commit();
    for name in [INSIDE, OUTSIDE, ABSENT] {
        test.write(name, &lines(&[]));
    }
    test.commit("Folders");
    let team = Team::sharing(test).await;
    team.bench.test.git(&["sparse-checkout", "set", "in"]);
    team
}

async fn put_aside(bench: &Bench) -> serde_json::Value {
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    json!({ "stash": stash })
}

/// Di uno c'è una versione in stage e un'altra nella cartella. Quello che non era sul disco non deve comparire.
#[tokio::test]
async fn a_file_comes_back_even_twice() {
    let team = team().await;
    let bench = &team.bench;
    bench.test.write(OUTSIDE, &lines(&[(2, "READY")]));
    bench.test.git(&["add", "--sparse", OUTSIDE]);
    bench
        .test
        .write(OUTSIDE, &lines(&[(2, "READY"), (9, "WORK")]));
    let before = bench.picture();
    let stash = put_aside(bench).await;
    for operation in ["stash.apply", "stash.pop"] {
        let outcome = bench.call(operation, stash.clone()).await;
        assert_eq!(outcome, done(false), "{operation}");
        // Il primo elenco sono i riferimenti: lo stash tenuto c'è ancora.
        assert_eq!(bench.picture()[1..], before[1..], "{operation}");
        assert_eq!(bench.text(ABSENT), None, "{operation}");
    }
}

/// Insieme a ciò che è arrivato nel frattempo, con e senza qualcos'altro in stage.
#[tokio::test]
async fn a_file_comes_back_with_what_arrived() {
    for is_another_staged in [false, true] {
        let case = format!("another in stage: {is_another_staged}");
        let team = team().await;
        let bench = &team.bench;
        bench.test.write(OUTSIDE, &lines(&[(9, "WORK")]));
        bench.test.write(INSIDE, &lines(&[(3, "INSIDE")]));
        if is_another_staged {
            bench.test.git(&["add", INSIDE]);
        }
        team.colleague_sends(OUTSIDE, &lines(&[(2, "THEIRS")]));
        team.fetch().await;
        let before = bench.picture();
        assert_eq!(team.pull("merge").await["kind"], "done", "{case}");
        let joined = lines(&[(2, "THEIRS"), (9, "WORK")]);
        assert_eq!(bench.text(OUTSIDE), Some(joined), "{case}");
        assert_eq!(bench.text(INSIDE), Some(lines(&[(3, "INSIDE")])), "{case}");
        assert_eq!(bench.stashes(), 0, "{case}");
        undo(bench).await;
        assert_eq!(bench.picture(), before, "{case}");
    }
}

/// Il collega ha già inviato la mia stessa modifica, insieme a un'altra: non ho più nulla di diverso.
#[tokio::test]
async fn a_file_without_changes_does_not_appear() {
    let team = team().await;
    let bench = &team.bench;
    bench.test.write(OUTSIDE, &lines(&[(9, "WORK")]));
    let stash = put_aside(bench).await;
    team.colleague_sends(OUTSIDE, &lines(&[(2, "THEIRS"), (9, "WORK")]));
    bench.terminal(&["pull", "--quiet"]);
    let outcome = bench.call("stash.pop", stash).await;
    assert_eq!(outcome, done(false));
    let status = bench.test.git(&["status", "--porcelain"]);
    assert_eq!(status, "");
}

/// Un conflitto in un file dentro al cono non fa perdere quello fuori.
#[tokio::test]
async fn a_file_comes_back_beside_a_clash() {
    let team = team().await;
    let bench = &team.bench;
    bench.test.write(OUTSIDE, &lines(&[(9, "WORK")]));
    bench.test.write(INSIDE, &lines(&[(3, "WORK")]));
    team.colleague.write(OUTSIDE, &lines(&[(2, "THEIRS")]));
    team.colleague_sends(INSIDE, &lines(&[(3, "THEIRS")]));
    team.fetch().await;
    let before = bench.picture();
    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    let joined = lines(&[(2, "THEIRS"), (9, "WORK")]);
    assert_eq!(bench.text(OUTSIDE).as_ref(), Some(&joined));
    let choice = json!({ "path": INSIDE, "side": "theirs" });
    bench.call("conflict.choose", choice).await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome["kind"], "done");
    assert_eq!(bench.text(OUTSIDE), Some(joined));
    assert_eq!(bench.text(INSIDE), Some(lines(&[(3, "WORK")])));
    undo(bench).await;
    assert_eq!(bench.picture(), before);
}

/// Il collega ha dato al file un altro nome: le mie modifiche vanno lì, anche se è sempre fuori dal cono.
#[tokio::test]
async fn a_file_comes_back_with_its_new_name() {
    const MOVED: &str = "out/moved.txt";
    for is_another_clashing in [false, true] {
        let case = format!("another clashes: {is_another_clashing}");
        let team = team().await;
        let bench = &team.bench;
        bench.test.write(OUTSIDE, &lines(&[(9, "WORK")]));
        bench.test.write(INSIDE, &lines(&[(3, "WORK")]));
        bench.test.git(&["add", INSIDE]);
        team.colleague.git(&["mv", OUTSIDE, MOVED]);
        if is_another_clashing {
            team.colleague.write(INSIDE, &lines(&[(3, "THEIRS")]));
        }
        team.colleague_sends(MOVED, &lines(&[(2, "THEIRS")]));
        team.fetch().await;
        let before = bench.picture();
        let kind = if is_another_clashing {
            "conflicts"
        } else {
            "done"
        };
        assert_eq!(team.pull("merge").await["kind"], kind, "{case}");
        if is_another_clashing {
            let choice = json!({ "path": INSIDE, "side": "theirs" });
            bench.call("conflict.choose", choice).await;
            bench.call("paused.continue", json!({})).await;
        }
        let joined = lines(&[(2, "THEIRS"), (9, "WORK")]);
        assert_eq!(bench.text(MOVED), Some(joined), "{case}");
        assert_eq!(bench.text(INSIDE), Some(lines(&[(3, "WORK")])), "{case}");
        undo(bench).await;
        assert_eq!(bench.picture(), before, "{case}");
    }
}

/// Un generatore ha già ricreato il file con il nome di prima: quello nuovo manca lo stesso.
#[tokio::test]
async fn a_file_comes_back_with_its_new_name_even_if_the_old_one_is_there() {
    const MOVED: &str = "out/moved.txt";
    let team = team().await;
    let bench = &team.bench;
    bench.test.write(OUTSIDE, &lines(&[(9, "WORK")]));
    bench.test.write(INSIDE, &lines(&[(3, "WORK")]));
    bench.test.git(&["add", INSIDE]);
    let stash = put_aside(bench).await;
    team.colleague.git(&["mv", OUTSIDE, MOVED]);
    team.colleague_sends(MOVED, &lines(&[(2, "THEIRS")]));
    bench.terminal(&["pull", "--quiet"]);
    bench.test.write(OUTSIDE, "generated\n");
    let outcome = bench.call("stash.pop", stash).await;
    let joined = lines(&[(2, "THEIRS"), (9, "WORK")]);
    assert_eq!(bench.text(MOVED), Some(joined), "{outcome}");
    assert_eq!(bench.text(OUTSIDE).as_deref(), Some("generated\n"));
}

/// Abbiamo creato tutti e due un file con lo stesso nome: git si ferma lì, e degli altri non dice nulla.
#[tokio::test]
async fn a_file_comes_back_beside_two_new_ones_with_the_same_name() {
    let team = team().await;
    let bench = &team.bench;
    bench.test.write(OUTSIDE, &lines(&[(9, "WORK")]));
    bench.test.write(INSIDE, &lines(&[(3, "WORK")]));
    bench.test.git(&["add", INSIDE]);
    bench.test.write("new.txt", "mine\n");
    team.colleague_sends("new.txt", "theirs\n");
    team.fetch().await;
    let before = bench.picture();
    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    let choice = json!({ "path": "new.txt", "side": "theirs" });
    bench.call("conflict.choose", choice).await;
    bench.call("paused.continue", json!({})).await;
    assert_eq!(bench.text(OUTSIDE), Some(lines(&[(9, "WORK")])));
    assert_eq!(bench.text(INSIDE), Some(lines(&[(3, "WORK")])));
    assert_eq!(bench.text("new.txt").as_deref(), Some("mine\n"));
    undo(bench).await;
    assert_eq!(bench.picture(), before);
}
