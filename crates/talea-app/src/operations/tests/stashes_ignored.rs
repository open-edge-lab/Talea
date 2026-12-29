//! Uno stash che porta un file dove adesso ce n'è uno ignorato, come `.env`: lo stato non lo elenca, e git ci
//! scriverebbe sopra senza dirlo.

use serde_json::json;
use talea_testkit::TestRepository;

use super::bench::{Bench, blocked, done};

const NAME: &str = "local.env";

/// `*.env` è ignorato. `local.env` era stato messo in stage lo stesso, ed è finito in uno stash.
async fn with_ignored_in_a_stash() -> (Bench, String) {
    let test = TestRepository::with_commit();
    test.write(".gitignore", "*.env\nbuild/\n");
    test.write("shared.txt", "a\n");
    test.commit("Second");
    test.write(NAME, "PUT ASIDE\n");
    test.git(&["add", "--force", NAME]);
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    (bench, stash)
}

#[tokio::test]
async fn a_newer_ignored_file_is_not_covered() {
    let (bench, stash) = with_ignored_in_a_stash().await;
    bench.test.write(NAME, "WRITTEN LATER\n");
    for operation in ["stash.apply", "stash.pop"] {
        let outcome = bench.call(operation, json!({ "stash": stash })).await;
        assert_eq!(outcome, blocked(&[NAME]), "{operation}");
        assert_eq!(bench.text(NAME).as_deref(), Some("WRITTEN LATER\n"));
    }
    assert_eq!(bench.stashes(), 1);
    // Spostato quello, lo stash torna.
    bench.test.git(&["clean", "--quiet", "--force", "-x"]);
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.text(NAME).as_deref(), Some("PUT ASIDE\n"));
}

#[tokio::test]
async fn the_same_ignored_file_is_not_in_the_way() {
    let (bench, stash) = with_ignored_in_a_stash().await;
    bench.test.write(NAME, "PUT ASIDE\n");
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.text(NAME).as_deref(), Some("PUT ASIDE\n"));
}

/// Era registrato, poi un commit lo ha tolto e ignorato: git mostrerebbe un conflitto, con al suo posto quello vecchio.
#[tokio::test]
async fn a_file_that_a_commit_started_to_ignore_is_not_covered() {
    let test = TestRepository::with_commit();
    test.write(NAME, "FIRST\n");
    test.commit("Second");
    test.write(NAME, "PUT ASIDE\n");
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    bench.test.git(&["rm", "--quiet", NAME]);
    bench.test.write(".gitignore", "*.env\n");
    bench.test.commit("Ignored");
    bench.test.write(NAME, "WRITTEN LATER\n");
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(outcome, blocked(&[NAME]));
    assert_eq!(bench.text(NAME).as_deref(), Some("WRITTEN LATER\n"));
    assert_eq!(bench.stashes(), 1);
}

/// Lo ha tolto solo dallo stage, perché d'ora in poi sia ignorato: nell'ultimo commit c'è ancora.
#[tokio::test]
async fn a_file_taken_out_of_the_stage_is_not_covered() {
    let test = TestRepository::with_commit();
    test.write(NAME, "FIRST\n");
    test.commit("Second");
    test.write(NAME, "PUT ASIDE\n");
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    bench.test.git(&["rm", "--quiet", "--cached", NAME]);
    bench.test.write(".gitignore", "*.env\n");
    bench.test.write(NAME, "WRITTEN LATER\n");
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(bench.text(NAME).as_deref(), Some("WRITTEN LATER\n"));
    assert_eq!(outcome, blocked(&[NAME]));
    assert_eq!(bench.stashes(), 1);
}

/// Al posto di un file c'è una cartella con solo file ignorati, o il contrario.
#[tokio::test]
async fn ignored_files_do_not_leave_with_their_folder() {
    let test = TestRepository::with_commit();
    test.write(".gitignore", "*.env\nplace\n");
    test.commit("Second");
    test.write("folder", "PUT ASIDE\n");
    test.write("place/new.txt", "PUT ASIDE\n");
    test.git(&["add", "--force", "folder", "place/new.txt"]);
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    bench.test.write("folder/secret.env", "WRITTEN LATER\n");
    bench.test.write("place", "WRITTEN LATER\n");
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(outcome, blocked(&["folder", "place/new.txt"]));
    for name in ["folder/secret.env", "place"] {
        assert_eq!(bench.text(name).as_deref(), Some("WRITTEN LATER\n"));
    }
    assert_eq!(bench.stashes(), 1);
}

/// Un nome che cambia solo nelle maiuscole è lo stesso file su Windows e macOS: non è un altro da proteggere.
#[tokio::test]
async fn a_name_that_only_changes_case_comes_back() {
    let test = TestRepository::with_commit();
    test.write("readme.txt", "a\nb\nc\nd\ne\nf\n");
    test.commit("Second");
    test.git(&["mv", "readme.txt", "Readme.txt"]);
    test.write("Readme.txt", "a\nb\nc\nd\ne\nWORK\n");
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(outcome["kind"], "done", "{outcome}");
    assert!(bench.text("Readme.txt").unwrap().contains("WORK"));
}
