//! Un'operazione rifiutata, o che non riesce, rimette tutto com'era: tranne ciò che intanto ha salvato o registrato
//! qualcun altro.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::faults::Step;
use talea_testkit::TestRepository;

use super::{Elsewhere, Find, Moment};
use crate::operations::tests::bench::{Bench, merge_topic as merge, with_two_stories};
use crate::operations::tests::notebooks_back::changed;
use crate::operations::tests::pulling::lines;
use crate::operations::tests::pulling::notebooks::{NOTEBOOK, RESULT, with_results};

const NEW_RESULT: &str = "result: computed just now\n";
const WRITTEN: &str = "written right then\n";

/// Il comando che cambia la cartella.
const AT_THE_CHANGE: Find = |names| {
    let wanted = ["merge", "reset", "switch"];
    names.iter().rposition(|name| wanted.contains(name))
};

fn with_old_results() -> TestRepository {
    let test = changed(with_results(), &[NOTEBOOK], false);
    test.write(NOTEBOOK, &(lines(&[]) + RESULT));
    test.git(&["add", NOTEBOOK]);
    test
}

/// Jupyter salva lo stesso codice, con risultati nuovi, un attimo prima che git cominci: git si rifiuta proprio per
/// quello, e i risultati di prima non devono tornare sopra ai nuovi.
#[tokio::test]
async fn results_saved_right_before_a_refusal_stay() {
    let switching = json!({ "name": "topic", "localChanges": "keep" });
    for (operation, input) in [("merge.start", merge("keep")), ("branch.switch", switching)] {
        let bench = Bench::trusting(with_old_results()).await;
        let twin = Bench::trusting(with_old_results()).await;
        let starting = Moment {
            operation,
            input,
            step: Step::Changing,
            find: AT_THE_CHANGE,
        };
        let newest = lines(&[]) + NEW_RESULT;
        let content = newest.clone();
        let saving = Elsewhere::of(&bench).does(move |here| here.write(NOTEBOOK, &content));
        let outcome = starting.with(&bench, &twin, saving).await;
        let is_refused = outcome.as_ref().map_or(true, |it| it["kind"] != "done");
        assert!(is_refused, "{operation}: {outcome:?}");
        assert_eq!(bench.text(NOTEBOOK), Some(newest), "{operation}");
    }
}

/// Lo stesso con il notebook appena portato da git, rieseguito mentre un hook lavora. Un altro file non si è potuto
/// sostituire, e si torna indietro.
#[cfg(windows)]
#[tokio::test]
async fn results_saved_while_a_hook_works_stay() {
    let test = with_results();
    // Viene dopo il notebook.
    test.write("zoo.txt", "zoo\n");
    test.commit("Zoo");
    let bench = Bench::trusting(changed(test, &[NOTEBOOK, "zoo.txt"], false)).await;
    let newest = lines(&[(2, "TOPIC")]) + NEW_RESULT;
    std::fs::write(bench.test.parent().join("newest"), &newest).unwrap();
    let hook = format!("[ -e ../once ] || {{ touch ../once; cp ../newest {NOTEBOOK}; }}");
    bench.user_hook("post-checkout", &hook);
    let holding = bench.hold("zoo.txt");
    let input = json!({ "name": "topic", "localChanges": "put_aside" });
    let refused = bench.try_call("branch.switch", input).await;
    drop(holding);
    assert_eq!(refused, Err(ErrorCode::FileNotWritable));
    assert_eq!(bench.text(NOTEBOOK), Some(newest));
}

/// Una parte di un file è in stage, e il resto no.
fn partly_staged() -> TestRepository {
    let test = with_two_stories();
    test.write("README.md", "staged\n");
    test.git(&["add", "README.md"]);
    test.write("README.md", "staged\nand more\n");
    test
}

/// Riporta indietro il branch, mentre dal terminale qualcuno registra ogni modifica un attimo prima che si sposti.
async fn reset_right_after_a_commit(operation: &str) -> (Bench, Result<Value, ErrorCode>) {
    let bench = Bench::new(partly_staged()).await;
    let twin = Bench::new(partly_staged()).await;
    // Di due repository identici non lo sono gli identificatori dei commit.
    let moving = |bench: &Bench| Moment {
        operation,
        input: json!({ "commit": bench.test.git(&["rev-parse", "HEAD~1"]) }),
        step: Step::Changing,
        find: AT_THE_CHANGE,
    };
    let position = moving(&twin).position(&twin).await;
    let committing = Elsewhere::of(&bench).does(|here| {
        here.write("README.md", WRITTEN);
        here.git(&["commit", "--quiet", "--all", "--message", "Fix"]);
    });
    let outcome = moving(&bench).at(position, &bench, committing).await;
    (bench, outcome)
}

/// Il commit resta com'è, e niente di prima gli torna sopra, nemmeno in stage. Ciò che si era già scartato va nel
/// cestino, e l'utente lo legge.
#[tokio::test]
async fn a_commit_made_right_before_a_reset_stays_as_it_is() {
    let nothing: &[&str] = &[];
    for (operation, expected, kept) in [
        ("branch.reset", ErrorCode::FilesChanged, nothing),
        (
            "branch.reset_hard",
            ErrorCode::LocalChangesTrashed,
            &["staged\nand more\n"],
        ),
    ] {
        let (bench, outcome) = reset_right_after_a_commit(operation).await;
        assert_eq!(outcome, Err(expected), "{operation}");
        assert!(bench.subjects().starts_with("Fix, "), "{operation}");
        assert_eq!(bench.text("README.md").as_deref(), Some(WRITTEN));
        let status = bench.test.git(&["status", "--porcelain"]);
        assert_eq!(status, "", "{operation}");
        let trash = std::fs::read_dir(bench.test.parent().join("trash"));
        let copies = trash.into_iter().flatten();
        let copies = copies.map(|copy| std::fs::read_to_string(copy.unwrap().path()).unwrap());
        assert_eq!(copies.collect::<Vec<_>>(), kept, "{operation}");
    }
}
