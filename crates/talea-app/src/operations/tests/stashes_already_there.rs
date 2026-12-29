//! Uno stash ripreso quando nella cartella c'è già ciò che contiene: perché lo si era ripreso tenendone la copia, o
//! perché Talea si è chiusa subito dopo averlo creato. Git non scrive su un file che c'è, e per fargli posto non deve
//! sparire nulla.

use serde_json::json;
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Faults, Step};
use talea_testkit::TestRepository;

use super::bench::{Bench, blocked, done};

const NAME: &str = "shared.txt";
const MOVED: &str = "moved.txt";

/// Dodici righe, alcune cambiate.
fn lines(changed: &[(usize, &str)]) -> String {
    let line = |number| {
        let known = changed.iter().find(|(place, _)| *place == number);
        known.map_or_else(
            || format!("line {number}\n"),
            |(_, text)| format!("{text}\n"),
        )
    };
    (1..=12).map(line).collect()
}

/// Un file nell'ultimo commit.
fn with_file() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write(NAME, &lines(&[]));
    test.commit("Second");
    test
}

/// Lo stesso, con una riga aggiunta da un commit che poi si annullerà.
fn with_my_commit() -> TestRepository {
    let test = with_file();
    test.write(NAME, &lines(&[(2, "COMMITTED")]));
    test.commit("Mine");
    test
}

/// Mette tutto da parte e lo riprende, tenendo anche lo stash.
async fn put_aside_and_back(bench: &Bench) -> String {
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    let outcome = bench.call("stash.apply", json!({ "stash": stash })).await;
    assert_eq!(outcome, done(false));
    stash
}

/// Le righe del commit annullato sono solo nella cartella.
#[tokio::test]
async fn the_lines_of_an_undone_commit_stay() {
    let test = with_my_commit();
    let whole = lines(&[(2, "COMMITTED"), (9, "LATER")]);
    test.write(NAME, &whole);
    let bench = Bench::new(test).await;
    let stash = json!({ "stash": put_aside_and_back(&bench).await });
    bench.terminal(&["reset", "--quiet", "HEAD~1"]);
    let outcome = bench.call("stash.pop", stash.clone()).await;
    assert_eq!(outcome, blocked(&[NAME]));
    assert_eq!(bench.text(NAME).unwrap(), whole);
    assert_eq!(bench.stashes(), 1);
    // Registrate le modifiche, lo stash torna senza togliere nulla.
    bench.test.commit("Everything");
    bench.call("stash.pop", stash).await;
    let back = bench.text(NAME).unwrap();
    assert!(
        back.contains("COMMITTED") && back.contains("LATER"),
        "{back}"
    );
}

/// Nello stash il file ha anche preso un altro nome: git ci unisce ciò che è cambiato con quello di prima.
#[tokio::test]
async fn the_lines_of_an_undone_commit_stay_in_a_moved_file() {
    let test = with_my_commit();
    test.git(&["mv", NAME, MOVED]);
    let whole = lines(&[(2, "COMMITTED"), (9, "LATER")]);
    test.write(MOVED, &whole);
    test.git(&["add", MOVED]);
    let bench = Bench::new(test).await;
    let stash = json!({ "stash": put_aside_and_back(&bench).await });
    bench.terminal(&["reset", "--quiet", "HEAD~1"]);
    let outcome = bench.call("stash.pop", stash).await;
    assert_eq!(bench.text(MOVED).unwrap(), whole, "{outcome}");
    assert_eq!(outcome, blocked(&[MOVED]));
    assert_eq!(bench.stashes(), 1);
}

/// Dopo averlo annullato ne ha creato un altro, che si scontra con lo stash: nel conflitto quelle righe mancherebbero.
#[tokio::test]
async fn the_lines_of_an_undone_commit_stay_where_there_is_a_clash() {
    let test = with_my_commit();
    let whole = lines(&[(2, "COMMITTED"), (9, "LATER")]);
    test.write(NAME, &whole);
    let bench = Bench::new(test).await;
    let stash = json!({ "stash": put_aside_and_back(&bench).await });
    bench.terminal(&["reset", "--quiet", "HEAD~1"]);
    bench.test.write(NAME, &lines(&[(9, "OTHER")]));
    bench.test.commit("Other");
    bench.test.write(NAME, &whole);
    let outcome = bench.call("stash.pop", stash).await;
    assert_eq!(bench.text(NAME).unwrap(), whole, "{outcome}");
    assert_eq!(outcome, blocked(&[NAME]));
}

/// Uno spostamento in stage: lo stage ha già eliminato il nome di prima.
#[tokio::test]
async fn a_staged_move_comes_back_over_itself() {
    let test = with_file();
    test.git(&["mv", NAME, MOVED]);
    test.write(MOVED, &lines(&[(9, "WORK")]));
    test.git(&["add", MOVED]);
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let stash = json!({ "stash": put_aside_and_back(&bench).await });
    let outcome = bench.call("stash.pop", stash).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.picture(), before);
}

/// Un filtro toglie da ciò che si registra i risultati di un notebook.
fn with_filter() -> TestRepository {
    let test = with_file();
    test.write(".gitattributes", "shared.txt filter=results\n");
    test.commit("Results");
    test.git(&["config", "filter.results.clean", "sed -e /^result/d"]);
    test.git(&["config", "filter.results.smudge", "cat"]);
    test
}

/// Per git il file resta com'è nello stash, anche quando ci sono dei risultati nuovi.
async fn with_results() -> (Bench, serde_json::Value) {
    let test = with_filter();
    test.write(NAME, &results_of("first"));
    let bench = Bench::trusting(test).await;
    let stash = json!({ "stash": put_aside_and_back(&bench).await });
    (bench, stash)
}

fn results_of(night: &str) -> String {
    lines(&[(9, "WORK")]) + &format!("result of the {night} night\n")
}

#[tokio::test]
async fn what_a_filter_leaves_out_stays() {
    let (bench, stash) = with_results().await;
    bench.test.write(NAME, &results_of("second"));
    let outcome = bench.call("stash.pop", stash).await;
    assert_eq!(bench.text(NAME).unwrap(), results_of("second"), "{outcome}");
}

/// Il notebook si salva da solo quando Talea ne ha già fatto una copia, e un attimo prima che lo tolga.
#[tokio::test]
async fn what_a_filter_leaves_out_stays_even_if_it_is_saved_right_then() {
    let count = Faults::default();
    let (bench, stash) = with_results().await;
    count.during(bench.try_call("stash.pop", stash)).await;
    // Dopo la copia, il primo a leggere un commit è chi cerca i file da togliere.
    let looking = count.reached(Step::Reading);
    let looking = looking.iter().position(|name| *name == "ls-tree").unwrap();
    let (bench, stash) = with_results().await;
    let place = bench.test.work_tree().join(NAME);
    let save = move || std::fs::write(place, results_of("second")).unwrap();
    let saving = Faults::at(Step::Reading, looking, Fault::Meanwhile(Box::new(save)));
    let outcome = saving.during(bench.try_call("stash.pop", stash)).await;
    assert_eq!(
        bench.text(NAME).unwrap(),
        results_of("second"),
        "{outcome:?}"
    );
    assert_eq!(outcome, Some(Err(ErrorCode::FilesChanged)));
    assert_eq!(bench.stashes(), 1);
}

/// Il codice dello stash è un altro, e intanto si è rilanciato quello registrato: cambiano solo i risultati. Per lo stato
/// il file è modificato, ma git non lo difende sempre.
#[tokio::test]
async fn new_results_of_the_registered_code_are_not_covered() {
    for is_staged in [false, true] {
        let test = with_filter();
        test.write(NAME, &results_of("first"));
        if is_staged {
            test.git(&["add", NAME]);
        }
        let bench = Bench::trusting(test).await;
        bench.call("stash.push", json!({ "message": null })).await;
        let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
        let newest = lines(&[]) + "result of the second night\n";
        bench.test.write(NAME, &newest);
        let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
        assert_eq!(bench.text(NAME), Some(newest), "staged: {is_staged}");
        assert_eq!(outcome, blocked(&[NAME]), "staged: {is_staged}");
        assert_eq!(bench.stashes(), 1, "staged: {is_staged}");
    }
}

/// Un editor ha riscritto il file cambiando solo i fine riga: non c'è nulla da difendere.
#[tokio::test]
async fn line_endings_alone_do_not_stop_a_stash() {
    let windows = |text: String| text.replace('\n', "\r\n");
    let test = TestRepository::with_commit();
    test.git(&["config", "core.autocrlf", "true"]);
    test.write(NAME, &windows(lines(&[])));
    test.commit("Second");
    test.write(NAME, &windows(lines(&[(9, "WORK")])));
    test.git(&["add", NAME]);
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    bench.test.write(NAME, &lines(&[]));
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(outcome, done(false));
    assert!(bench.text(NAME).unwrap().contains("WORK"));
}

/// Fra le modifiche c'è un file eliminato, in stage o no: ripreso due volte, resta eliminato.
#[tokio::test]
async fn a_deleted_file_is_not_in_the_way() {
    for is_staged in [false, true] {
        let test = with_file();
        std::fs::remove_file(test.work_tree().join(NAME)).unwrap();
        if is_staged {
            test.git(&["add", "--all"]);
        }
        let bench = Bench::new(test).await;
        let before = bench.test.git(&["status", "--porcelain"]);
        let stash = json!({ "stash": put_aside_and_back(&bench).await });
        let outcome = bench.call("stash.pop", stash).await;
        assert_eq!(outcome, done(false), "staged: {is_staged}");
        assert_eq!(bench.text(NAME), None, "staged: {is_staged}");
        let status = bench.test.git(&["status", "--porcelain"]);
        assert_eq!(status, before, "staged: {is_staged}");
        assert_eq!(bench.stashes(), 0, "staged: {is_staged}");
    }
}

/// Una parte delle modifiche è già in un commit: il resto torna.
#[tokio::test]
async fn a_stash_comes_back_after_committing_a_part_of_it() {
    let test = with_file();
    let whole = lines(&[(2, "FIRST"), (9, "SECOND")]);
    test.write(NAME, &whole);
    let bench = Bench::new(test).await;
    let stash = json!({ "stash": put_aside_and_back(&bench).await });
    bench.test.write(NAME, &lines(&[(2, "FIRST")]));
    bench.test.commit("A part");
    bench.test.write(NAME, &whole);
    assert_eq!(bench.call("stash.pop", stash).await, done(false));
    assert_eq!(bench.text(NAME).unwrap(), whole);
    assert_eq!(bench.stashes(), 0);
}
