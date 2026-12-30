//! Un notebook torna intero, con i risultati che git non registra: allora non c'è nulla da dire, anche se intanto una
//! copia è finita nel cestino.

use serde_json::json;
use talea_testkit::TestRepository;

use super::bench::{Bench, rebase_topic as rebase};
use super::pulling::lines;
use super::pulling::notebooks::{NOTEBOOK, RESULT, with_results};

fn with_changes(names: &[&str], is_apart: bool) -> TestRepository {
    changed(with_results(), names, is_apart)
}

/// `topic` cambia questi file. Se `is_apart`, anche `main` ha un commit in più.
pub(super) fn changed(test: TestRepository, names: &[&str], is_apart: bool) -> TestRepository {
    test.git(&["switch", "--quiet", "--create", "topic"]);
    for name in names {
        test.write(name, &lines(&[(2, "TOPIC")]));
    }
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    if is_apart {
        test.write("other.txt", &lines(&[(2, "MINE")]));
        test.commit("Mine");
    }
    test
}

/// Il notebook è già in un commit, e per git non è cambiato. L'operazione lo sostituisce, e poi si ferma su un file che
/// un altro programma tiene aperto.
#[cfg(windows)]
#[tokio::test]
async fn results_are_back_after_a_failure() {
    use super::bench::merge_topic as merge;
    use talea_core::ErrorCode;

    let whole = lines(&[]) + RESULT;
    let switching = json!({ "name": "topic", "localChanges": "put_aside" });
    for (operation, input) in [
        ("merge.start", merge("put_aside")),
        ("branch.switch", switching),
    ] {
        let test = with_results();
        // Viene dopo il notebook.
        test.write("zoo.txt", "zoo\n");
        test.commit("Zoo");
        let bench = Bench::trusting(changed(test, &[NOTEBOOK, "zoo.txt"], false)).await;
        bench.test.write(NOTEBOOK, &whole);
        bench.test.git(&["add", NOTEBOOK]);
        let before = bench.picture();
        let holding = bench.hold("zoo.txt");
        let refused = bench.refused(operation, input.clone()).await;
        assert_eq!(refused, ErrorCode::FileNotWritable, "{operation}");
        assert_eq!(bench.text(NOTEBOOK), Some(whole.clone()), "{operation}");
        assert_eq!(bench.picture(), before, "{operation}");
        // E per git non è cambiato nulla: dal terminale si riprova.
        assert_eq!(
            bench.test.git(&["status", "--porcelain"]),
            "",
            "{operation}"
        );
        drop(holding);
        // Della copia nel cestino non parla nessun altro.
        let here = bench.test.git(&["rev-parse", "HEAD"]);
        let creating = json!({ "name": "fresh", "start": here, "switch": null });
        let created = bench.call("branch.create", creating).await;
        assert_eq!(created["keptInTrash"], json!([]), "{operation}");
        // Riuscendo, i risultati sono solo lì.
        let outcome = bench.call(operation, input).await;
        assert_eq!(outcome["keptInTrash"], json!([NOTEBOOK]), "{operation}");
        assert_eq!(bench.copy_in_trash(), Some(whole.clone()), "{operation}");
    }
}

/// Un collega senza il filtro lo ha registrato con i risultati. Se l'operazione che lo porta non riesce se ne va come
/// gli altri file: è identico a ciò che ha scritto git.
#[cfg(windows)]
#[tokio::test]
async fn a_notebook_registered_with_its_results_goes_away_again() {
    use talea_core::ErrorCode;

    for own in [lines(&[]), lines(&[]) + "result: mine\n"] {
        let test = with_results();
        test.write("zoo.txt", "zoo\n");
        test.commit("Zoo");
        test.git(&["switch", "--quiet", "--create", "topic"]);
        test.write(NOTEBOOK, &(lines(&[(2, "TOPIC")]) + RESULT));
        test.write("zoo.txt", "TOPIC\n");
        test.git(&["-c", "filter.results.clean=cat", "add", "--all"]);
        test.git(&["commit", "--quiet", "--message", "Topic"]);
        let unfiltered = ["-c", "filter.results.clean=cat"];
        test.git(&[&unfiltered[..], &["switch", "--quiet", "main"]].concat());
        let bench = Bench::trusting(test).await;
        bench.test.write(NOTEBOOK, &own);
        bench.test.git(&["add", NOTEBOOK]);
        let before = bench.picture();
        let holding = bench.hold("zoo.txt");
        let switching = json!({ "name": "topic", "localChanges": "put_aside" });
        let refused = bench.refused("branch.switch", switching).await;
        drop(holding);
        assert_eq!(refused, ErrorCode::FileNotWritable);
        assert_eq!(bench.text(NOTEBOOK), Some(own));
        assert_eq!(bench.picture(), before);
        assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
    }
}

#[tokio::test]
async fn undo_tells_only_of_what_is_missing() {
    let whole = lines(&[(9, "CODE")]) + RESULT;
    for is_replaced in [false, true] {
        let names: &[&str] = if is_replaced {
            &["other.txt", NOTEBOOK]
        } else {
            &["other.txt"]
        };
        let bench = Bench::trusting(with_changes(names, false)).await;
        bench.test.write(NOTEBOOK, &whole);
        let input = json!({ "name": "topic", "localChanges": "put_aside" });
        let outcome = bench.call("branch.switch", input).await;
        let expected = if is_replaced {
            json!([NOTEBOOK])
        } else {
            json!([])
        };
        assert_eq!(outcome["keptInTrash"], expected);
        let undone = bench.call("undo.last", json!({})).await;
        assert_eq!(bench.text(NOTEBOOK), Some(whole.clone()));
        assert_eq!(undone["keptInTrash"], json!([]), "replaced: {is_replaced}");
    }
}

/// Il rebase avrebbe cambiato anche il notebook, ma ci si rinuncia.
#[tokio::test]
async fn giving_up_brings_the_results_back() {
    let whole = lines(&[(9, "CODE")]) + RESULT;
    for names in [&["other.txt"][..], &["other.txt", NOTEBOOK]] {
        let bench = Bench::trusting(with_changes(names, true)).await;
        bench.test.write(NOTEBOOK, &whole);
        let before = bench.picture();
        let outcome = bench.call("rebase.start", rebase("put_aside")).await;
        assert_eq!(outcome["kind"], "conflicts");
        let abandoned = bench.call("paused.abort", json!({})).await;
        assert_eq!(bench.picture(), before, "{names:?}");
        assert_eq!(abandoned["keptInTrash"], json!([]), "{names:?}");
    }
}

/// Finché l'operazione è ferma si possono annullare le scelte. Del notebook parlerà la fine.
#[tokio::test]
async fn undoing_a_choice_says_nothing_of_who_is_waiting() {
    let mut bench = Bench::trusting(with_changes(&["other.txt"], true)).await;
    bench
        .test
        .write(NOTEBOOK, &(lines(&[(9, "CODE")]) + RESULT));
    let outcome = bench.call("rebase.start", rebase("put_aside")).await;
    assert_eq!(outcome["kind"], "conflicts");
    // Così le copie esatte non le ha più nessuno.
    bench.restart().await;
    let mine = json!({ "path": "other.txt", "side": "theirs" });
    bench.call("conflict.choose", mine.clone()).await;
    let undone = bench.call("undo.last", json!({})).await;
    assert_eq!(undone["keptInTrash"], json!([]));
    bench.call("conflict.choose", mine).await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome["keptInTrash"], json!([NOTEBOOK]));
}
