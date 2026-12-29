//! Un notebook con un filtro che toglie i risultati da ciò che si registra, come `nbstripout`. Se intanto un collega ne
//! ha cambiato il codice i risultati di prima non restano nella cartella: `git` non ne sa nulla. Li hanno Annulla e il
//! cestino.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::{Team, lines, undo};
use crate::operations::tests::bench::Bench;

pub const NOTEBOOK: &str = "work.nb";
/// Il nome della copia che va nel cestino.
const COPY: &str = "work.replaced.nb";
pub const RESULT: &str = "result of a night\n";

fn with_filter(clean: &str, smudge: &str, attributes: &str) -> TestRepository {
    let test = TestRepository::with_commit();
    test.git(&["config", "filter.results.clean", clean]);
    test.git(&["config", "filter.results.smudge", smudge]);
    test.write(".gitattributes", attributes);
    test.write(NOTEBOOK, &lines(&[]));
    test.write("other.txt", &lines(&[]));
    test.commit("Notebook");
    test
}

pub fn with_results() -> TestRepository {
    with_filter("sed -e /^result/d", "cat", "*.nb filter=results\n")
}

pub async fn team_with(test: TestRepository) -> Team {
    let team = Team::sharing(test).await;
    team.bench.trust().await;
    team
}

impl Bench {
    /// La copia nel cestino, che da lì si toglie.
    pub fn copy_in_trash(&self) -> Option<String> {
        let place = self.test.parent().join("trash").join(COPY);
        let content = std::fs::read_to_string(&place).ok()?;
        std::fs::remove_file(place).unwrap();
        Some(content)
    }
}

#[tokio::test]
async fn undo_brings_back_the_results_of_a_notebook() {
    for mine in [lines(&[]), lines(&[(9, "MINE")])] {
        let team = team_with(with_results()).await;
        let bench = &team.bench;
        let whole = mine + RESULT;
        bench.test.write(NOTEBOOK, &whole);
        team.colleague_sends(NOTEBOOK, &lines(&[(2, "THEIRS")]));
        team.fetch().await;
        assert_eq!(team.pull("merge").await["kind"], "done");
        assert!(bench.text(NOTEBOOK).unwrap().contains("THEIRS"));
        undo(bench).await;
        assert_eq!(bench.text(NOTEBOOK), Some(whole));
    }
}

/// Annulla vale finché Talea è aperta, e non conosce ciò che era già in un commit.
#[tokio::test]
async fn replaced_results_are_in_the_trash() {
    let mine = || lines(&[(9, "MINE")]);
    for (way, code, is_committed) in [
        ("merge", lines(&[]), false),
        ("merge", mine(), false),
        ("merge", mine(), true),
        ("rebase", mine(), false),
        ("rebase", mine(), true),
    ] {
        let case = format!(
            "{way}, committed: {is_committed}, {}",
            code.contains("MINE")
        );
        let team = team_with(with_results()).await;
        let bench = &team.bench;
        let whole = code + RESULT;
        bench.test.write(NOTEBOOK, &whole);
        if is_committed {
            bench.test.commit("Mine");
        }
        team.colleague_sends(NOTEBOOK, &lines(&[(2, "THEIRS")]));
        team.fetch().await;
        let outcome = team.pull(way).await;
        assert_eq!(outcome["kind"], "done", "{case}");
        assert_eq!(outcome["keptInTrash"], json!([NOTEBOOK]), "{case}");
        assert_eq!(bench.trashed(), COPY, "{case}");
        assert_eq!(bench.copy_in_trash(), Some(whole), "{case}");
        let now = bench.text(NOTEBOOK).unwrap();
        assert!(now.contains("THEIRS") && !now.contains(RESULT), "{case}");
    }
}

/// Ciò che non viene sostituito non serve nel cestino, e nemmeno ciò che git sa restituire.
#[tokio::test]
async fn only_what_would_be_lost_goes_to_the_trash() {
    let changed = lines(&[(2, "THEIRS")]);
    let invertible = || {
        with_filter(
            "sed -e s/line/LINE/",
            "sed -e s/LINE/line/",
            "*.nb filter=results\n",
        )
    };
    // Git scriverebbe gli altri fine riga: non è lavoro di nessuno.
    let windows = || {
        with_filter(
            "sed -e /^result/d",
            "cat",
            "*.nb filter=results text eol=crlf\n",
        )
    };
    for (test, mine, theirs) in [
        (with_results(), lines(&[]) + RESULT, "other.txt"),
        (with_results(), lines(&[(9, "MINE")]) + RESULT, "other.txt"),
        (with_results(), lines(&[(9, "MINE")]), NOTEBOOK),
        (invertible(), lines(&[(9, "MINE")]), NOTEBOOK),
        (windows(), lines(&[(9, "MINE")]), NOTEBOOK),
    ] {
        for way in ["merge", "rebase"] {
            let test = test.duplicate();
            let team = team_with(test).await;
            let bench = &team.bench;
            bench.test.write(NOTEBOOK, &mine);
            team.colleague_sends(theirs, &changed);
            team.fetch().await;
            let outcome = team.pull(way).await;
            assert_eq!(outcome["kind"], "done");
            assert_eq!(outcome["keptInTrash"], json!([]), "{way}, {theirs}");
            assert_eq!(bench.trashed(), "", "{way}, {theirs}");
            if theirs != NOTEBOOK {
                assert_eq!(bench.text(NOTEBOOK).as_ref(), Some(&mine), "{way}");
            }
        }
    }
}

/// Non solo un pull: tutto ciò che sostituisce dei file.
#[tokio::test]
async fn results_survive_every_operation() {
    let test = with_results();
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write(NOTEBOOK, &lines(&[(2, "TOPIC")]));
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    let bench = Bench::trusting(test).await;
    let run_again = |result: &str| {
        let whole = bench.text(NOTEBOOK).unwrap() + result;
        bench.test.write(NOTEBOOK, &whole);
        whole
    };
    let kept = json!([NOTEBOOK]);

    let whole = run_again("result 1\n");
    // Lo stato lo dà per modificato, anche se in un commit non finirebbe nulla.
    let switching = json!({ "name": "topic", "localChanges": "put_aside" });
    let switched = bench.call("branch.switch", switching).await;
    assert_eq!(
        (&switched["kind"], &switched["keptInTrash"]),
        (&json!("done"), &kept)
    );
    assert_eq!(bench.copy_in_trash().as_ref(), Some(&whole));

    // Tornando indietro ciò che c'era prima torna identico, e non serve altro.
    let undone = bench.call("undo.last", json!({})).await;
    assert_eq!(undone["keptInTrash"], json!([]));
    assert_eq!(bench.text(NOTEBOOK).as_ref(), Some(&whole));

    bench.test.write(NOTEBOOK, &lines(&[(5, "MINE")]));
    let whole = run_again("result 2\n");
    let stashed = bench.call("stash.push", json!({ "message": null })).await;
    assert_eq!(stashed["keptInTrash"], kept);
    assert_eq!(bench.copy_in_trash(), Some(whole.clone()));
    // Finché Talea è aperta tornano anche riprendendo lo stash.
    let stash = bench.test.git(&["rev-parse", "stash"]);
    let popped = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(popped["keptInTrash"], json!([]));
    assert_eq!(bench.text(NOTEBOOK), Some(whole));
}

/// Se non c'è un cestino non si sostituisce nulla.
#[tokio::test]
async fn without_a_trash_nothing_is_replaced() {
    let team = team_with(with_results()).await;
    let bench = &team.bench;
    let whole = lines(&[(9, "MINE")]) + RESULT;
    bench.test.write(NOTEBOOK, &whole);
    team.colleague_sends(NOTEBOOK, &lines(&[(2, "THEIRS")]));
    team.fetch().await;
    std::fs::remove_dir(bench.test.parent().join("trash")).unwrap();
    for way in ["merge", "rebase"] {
        assert_eq!(team.pull_refused(way).await, ErrorCode::FileNotWritable);
        assert_eq!(bench.text(NOTEBOOK).as_ref(), Some(&whole));
        assert_eq!(bench.text(COPY), None);
        assert_eq!(bench.stashes(), 0);
    }
    let status: Value = bench.status().await;
    assert_eq!(status["unstaged"][0]["path"], NOTEBOOK);
}
