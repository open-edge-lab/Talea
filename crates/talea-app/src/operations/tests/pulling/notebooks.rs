//! Un notebook con un filtro che toglie i risultati da ciò che si registra, come `nbstripout`. Se intanto un collega ne
//! ha cambiato il codice i risultati di prima non restano nella cartella: `git` non ne sa nulla. Li ha solo Annulla.

use talea_testkit::TestRepository;

use super::{Team, lines, undo};

const NOTEBOOK: &str = "work.nb";

fn with_filter() -> TestRepository {
    let test = TestRepository::with_commit();
    test.git(&["config", "filter.results.clean", "sed -e /^result/d"]);
    test.git(&["config", "filter.results.smudge", "cat"]);
    test.write(".gitattributes", "*.nb filter=results\n");
    test.write(NOTEBOOK, &lines(&[]));
    test.commit("Notebook");
    test
}

#[tokio::test]
async fn undo_brings_back_the_results_of_a_notebook() {
    for mine in [lines(&[]), lines(&[(9, "MINE")])] {
        let team = Team::sharing(with_filter()).await;
        let bench = &team.bench;
        bench.trust().await;
        let whole = mine + "result of a night\n";
        bench.test.write(NOTEBOOK, &whole);
        team.colleague_sends(NOTEBOOK, &lines(&[(2, "THEIRS")]));
        team.fetch().await;
        assert_eq!(team.pull("merge").await["kind"], "done");
        assert!(bench.text(NOTEBOOK).unwrap().contains("THEIRS"));
        undo(bench).await;
        assert_eq!(bench.text(NOTEBOOK), Some(whole));
    }
}
