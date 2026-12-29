//! Uno stash ripreso quando nella cartella c'è già ciò che contiene: perché lo si era ripreso tenendone la copia, o
//! perché Talea si è chiusa subito dopo averlo creato. Git non scrive su un file che c'è, e per fargli posto non deve
//! sparire nulla.

use serde_json::json;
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

/// Un filtro toglie da ciò che si registra i risultati di un notebook: per git il file è come nello stash, ma nella
/// cartella ce ne sono di nuovi.
#[tokio::test]
async fn what_a_filter_leaves_out_stays() {
    let test = with_file();
    test.write(".gitattributes", "shared.txt filter=results\n");
    test.commit("Results");
    test.git(&["config", "filter.results.clean", "sed -e /^result/d"]);
    test.git(&["config", "filter.results.smudge", "cat"]);
    test.write(
        NAME,
        &(lines(&[(9, "WORK")]) + "result of the first night\n"),
    );
    let bench = Bench::trusting(test).await;
    let stash = json!({ "stash": put_aside_and_back(&bench).await });
    let newest = lines(&[(9, "WORK")]) + "result of the second night\n";
    bench.test.write(NAME, &newest);
    let outcome = bench.call("stash.pop", stash).await;
    assert_eq!(bench.text(NAME).unwrap(), newest, "{outcome}");
}

/// Fuori da uno sparse checkout, ma sul disco: una versione in stage e un'altra nella cartella. Gli altri file di là
/// fuori restano dove sono.
#[tokio::test]
async fn a_file_outside_a_sparse_checkout_stays() {
    let test = TestRepository::with_commit();
    for name in ["in/file.txt", "out/file.txt", "out/absent.txt"] {
        test.write(name, &lines(&[]));
    }
    test.commit("Folders");
    test.git(&["sparse-checkout", "set", "in"]);
    let name = "out/file.txt";
    test.write(name, &lines(&[(2, "READY")]));
    test.git(&["add", "--sparse", name]);
    let whole = lines(&[(2, "READY"), (9, "WORK")]);
    test.write(name, &whole);
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let stash = json!({ "stash": put_aside_and_back(&bench).await });
    assert_eq!(bench.text(name), Some(whole));
    let outcome = bench.call("stash.pop", stash).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.picture(), before);
    assert_eq!(bench.text("out/absent.txt"), None);
}

/// Con un altro file in stage git registra fuori dal cono, ma sul disco non scrive.
#[tokio::test]
async fn a_file_outside_a_sparse_checkout_comes_back_beside_a_staged_one() {
    let test = TestRepository::with_commit();
    for name in ["in/file.txt", "out/file.txt"] {
        test.write(name, &lines(&[]));
    }
    test.commit("Folders");
    test.git(&["sparse-checkout", "set", "in"]);
    test.write("out/file.txt", &lines(&[(9, "WORK")]));
    test.write("in/file.txt", &lines(&[(3, "INSIDE")]));
    test.git(&["add", "in/file.txt"]);
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.picture(), before);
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
