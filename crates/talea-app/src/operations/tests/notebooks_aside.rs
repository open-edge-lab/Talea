//! Un notebook le cui modifiche non tornano subito al loro posto. Uno stash contiene solo ciò che git registra: i
//! risultati devono essere nel cestino prima che Talea si chiuda.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, merge_topic as merge, rebase_topic as rebase};
use super::pulling::lines;
use super::pulling::notebooks::{NOTEBOOK, RESULT, team_with, with_results};

/// `main` e `topic` cambiano la stessa riga di un file.
fn with_a_clash_in(name: &str) -> TestRepository {
    let test = with_results();
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write(name, &lines(&[(2, "TOPIC")]));
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write(name, &lines(&[(2, "MINE")]));
    test.commit("Mine");
    test
}

async fn choose_mine_and_go_on(bench: &Bench, name: &str) -> Value {
    // In un rebase la propria versione è quella che si riapplica.
    let mine = json!({ "path": name, "side": "theirs" });
    bench.call("conflict.choose", mine).await;
    bench.call("paused.continue", json!({})).await
}

/// Il rebase si ferma su un altro file. Finché è fermo il notebook aspetta nello stash, e Talea può chiudersi: allora
/// torna senza risultati, e l'utente deve sapere dove sono. Se no torna intero, e non c'è nulla da dire.
#[tokio::test]
async fn results_waiting_for_a_paused_operation_are_in_the_trash() {
    let whole = lines(&[(9, "CODE")]) + RESULT;
    for is_closed in [false, true] {
        let mut bench = Bench::trusting(with_a_clash_in("other.txt")).await;
        bench.test.write(NOTEBOOK, &whole);
        let outcome = bench.call("rebase.start", rebase("put_aside")).await;
        assert_eq!(outcome["kind"], "conflicts", "closed: {is_closed}");
        assert_eq!(bench.copy_in_trash().as_ref(), Some(&whole));
        if is_closed {
            bench.restart().await;
        }
        let outcome = choose_mine_and_go_on(&bench, "other.txt").await;
        assert_eq!(outcome["kind"], "done", "closed: {is_closed}");
        let now = bench.text(NOTEBOOK).unwrap();
        assert!(now.contains("CODE"), "closed: {is_closed}: {now}");
        let expected = if is_closed {
            json!([NOTEBOOK])
        } else {
            json!([])
        };
        assert_eq!(outcome["keptInTrash"], expected, "closed: {is_closed}");
        assert_eq!(now == whole, !is_closed, "{now}");
        assert_eq!(bench.trashed(), "", "closed: {is_closed}");
    }
}

/// Finché il rebase è fermo un'altra operazione può essere rifiutata, o non sostituire nulla: del notebook parla solo
/// chi lo riporta.
#[tokio::test]
async fn only_the_waiting_operation_tells_of_its_results() {
    let mut bench = Bench::trusting(with_a_clash_in("other.txt")).await;
    bench
        .test
        .write(NOTEBOOK, &(lines(&[(9, "CODE")]) + RESULT));
    let outcome = bench.call("rebase.start", rebase("put_aside")).await;
    assert_eq!(outcome["kind"], "conflicts");
    bench.restart().await;
    bench.test.write("notes.txt", "mine\n");
    let refused = bench
        .try_call("stash.push", json!({ "message": null }))
        .await;
    assert_eq!(refused, Err(ErrorCode::OperationPaused));
    let here = bench.test.git(&["rev-parse", "HEAD"]);
    let input = json!({ "name": "fresh", "start": here, "switch": null });
    let created = bench.call("branch.create", input).await;
    assert_eq!(created["keptInTrash"], json!([]));
    std::fs::remove_file(bench.test.work_tree().join("notes.txt")).unwrap();
    let outcome = choose_mine_and_go_on(&bench, "other.txt").await;
    assert_eq!(outcome["keptInTrash"], json!([NOTEBOOK]));
}

/// Il branch torna indietro, e con lui un notebook già in un commit: modifiche da scartare non ne ha, ma i risultati
/// non li ha nessun commit.
#[tokio::test]
async fn results_replaced_by_a_hard_reset_are_in_the_trash() {
    let test = with_results();
    let whole = lines(&[(2, "LATER")]) + RESULT;
    test.write(NOTEBOOK, &whole);
    test.commit("Later");
    let before = test.git(&["rev-parse", "HEAD~1"]);
    let bench = Bench::trusting(test).await;
    let input = json!({ "commit": before });
    let outcome = bench.call("branch.reset_hard", input).await;
    assert_eq!(outcome, json!({ "keptInTrash": [NOTEBOOK] }));
    assert_eq!(bench.text(NOTEBOOK), Some(lines(&[])));
    assert_eq!(bench.copy_in_trash(), Some(whole));
}

/// Risolto a mano e lanciato di nuovo: rinunciando all'operazione, ciò che si è scritto va nello stash.
#[tokio::test]
async fn results_of_a_resolved_notebook_are_in_the_trash() {
    let bench = Bench::trusting(with_a_clash_in(NOTEBOOK)).await;
    let before = bench.picture();
    let outcome = bench.call("merge.start", merge("keep")).await;
    assert_eq!(outcome["kind"], "conflicts");
    let whole = lines(&[(2, "BOTH")]) + RESULT;
    bench.test.write(NOTEBOOK, &whole);
    let abandoned = bench.call("paused.abort", json!({})).await;
    assert_eq!(abandoned["areChoicesStashed"], true);
    assert_eq!(abandoned["keptInTrash"], json!([NOTEBOOK]));
    assert_eq!(bench.copy_in_trash(), Some(whole));
    bench.test.git(&["stash", "drop", "--quiet"]);
    assert_eq!(bench.picture(), before);
}

/// Il branch non può tornare indietro, e le modifiche restano nello stash.
#[tokio::test]
async fn results_left_aside_after_a_pull_are_in_the_trash() {
    let team = team_with(with_results()).await;
    let bench = &team.bench;
    team.colleague_sends(NOTEBOOK, &lines(&[(2, "THEIRS")]));
    let first = lines(&[(2, "MINE")]) + RESULT;
    bench.test.write(NOTEBOOK, &first);
    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    assert_eq!(bench.copy_in_trash(), Some(first));
    bench.test.write(NOTEBOOK, &lines(&[(2, "BOTH")]));
    bench.test.git(&["add", NOTEBOOK]);
    bench.test.git(&["commit", "--quiet", "--message", "Both"]);
    let newest = lines(&[(2, "BOTH"), (9, "LATER")]) + "result of another night\n";
    bench.test.write(NOTEBOOK, &newest);
    let abandoned = bench.call("paused.abort", json!({})).await;
    assert_eq!(abandoned["isBranchBack"], false);
    assert_eq!(abandoned["keptInTrash"], json!([NOTEBOOK]));
    assert_eq!(bench.copy_in_trash(), Some(newest));
}

/// Se tornano subito, identiche, nel cestino non finisce nulla: nemmeno rinunciando a un'operazione.
#[tokio::test]
async fn results_that_come_back_need_no_copy() {
    let bench = Bench::trusting(with_a_clash_in("other.txt")).await;
    let whole = lines(&[]) + RESULT;
    let outcome = bench.call("rebase.start", rebase("keep")).await;
    assert_eq!(outcome["kind"], "conflicts");
    bench.test.write(NOTEBOOK, &whole);
    let abandoned = bench.call("paused.abort", json!({})).await;
    assert_eq!(abandoned["keptInTrash"], json!([]), "{abandoned}");
    assert_eq!(bench.text(NOTEBOOK), Some(whole));
    assert_eq!(bench.trashed(), "");
}
