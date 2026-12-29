//! File cambiati proprio mentre delle modifiche messe da parte tornano al loro posto.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::{TestRepository, write_script};

use super::bench::{Bench, blocked, done, merge_topic as merge, with_conflict, with_two_stories};
use super::meanwhile::{WAIT, WRITTEN, call_and_act};
use super::trust::switch_to_topic;
use super::waiting::stashed;

const NEW_IDEA: &str = "a new idea\n";

/// L'utente ha modificato `shared.txt`. Quando git glielo rimette dopo averlo messo da parte, un filtro dà il tempo a
/// un altro programma di scrivere `written`. Prima, finché il file è ancora al suo posto, non succede nulla.
async fn with_a_slow_filter(shared: &str, written: &str) -> Bench {
    let test = with_conflict();
    let program = test.parent().join("programs/slow.sh");
    let script = format!(
        "text=$(cat; echo x); case \"$text\" in *MINE*) \
        [ ! -e .git/refs/stash ] || grep -q MINE shared.txt || \
        printf 'a new idea\\n' > {written};; esac; \
        printf '%s' \"${{text%x}}\""
    );
    write_script(&program, &script);
    let program = program.to_string_lossy().replace('\\', "/");
    let smudge = format!("sh '{program}'");
    let global = test.global_config();
    let global = global.to_str().unwrap();
    let attributes = test.parent().join("attributes");
    std::fs::write(attributes, "shared.txt filter=slow\n").unwrap();
    for (key, value) in [
        ("filter.slow.clean", "cat"),
        ("filter.slow.smudge", smudge.as_str()),
        ("core.attributesFile", "../attributes"),
    ] {
        test.git(&["config", "--file", global, key, value]);
    }
    test.write("shared.txt", shared);
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    bench.trust().await;
    bench
}

const DOES_NOT_FIT: &str = "MINE\nb\nc\nd\ne\nf\ng\nh\n";
const FITS: &str = "MAIN\nb\nc\nd\ne\nf\ng\nMINE\n";

/// Un file nuovo non ha nulla a che fare con loro, nemmeno se non ci stanno.
#[tokio::test]
async fn a_new_file_stays() {
    let bench = with_a_slow_filter(DOES_NOT_FIT, "notes.txt").await;
    let outcome = bench.call("branch.switch", switch_to_topic("put_aside"));
    assert_eq!(outcome.await, done(true));
    assert_eq!(bench.text("notes.txt").as_deref(), Some(NEW_IDEA));
}

/// E nemmeno quando si annulla tutto.
#[tokio::test]
async fn a_new_file_stays_after_the_undo() {
    let bench = with_a_slow_filter(FITS, "notes.txt").await;
    let outcome = bench.call("branch.switch", switch_to_topic("put_aside"));
    assert_eq!(outcome.await, done(false));
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.text("notes.txt").as_deref(), Some(NEW_IDEA));
    assert_eq!(bench.text("shared.txt").as_deref(), Some(FITS));
}

/// Anche `README.md` era da parte: restano la versione nuova e, nello stash, quella di prima.
#[tokio::test]
async fn a_file_saved_again_has_both_versions() {
    let bench = with_a_slow_filter(DOES_NOT_FIT, "README.md").await;
    let outcome = bench.call("branch.switch", switch_to_topic("put_aside"));
    assert_eq!(outcome.await, done(true));
    assert_eq!(bench.text("README.md").as_deref(), Some(NEW_IDEA));
    assert_eq!(stashed(&bench, "README.md"), "mine");
}

/// Un file nuovo che solo l'ultimo commit ignora: mentre è da parte, lo stato non lo mostrerebbe.
#[tokio::test]
async fn an_ignored_file_written_again_stays() {
    let test = with_two_stories();
    test.write(".gitignore", "*.log\n");
    test.commit("Ignore");
    test.write(".gitignore", "*.tmp\n");
    test.write("notes.log", "mine\n");
    let bench = Bench::new(test).await;
    bench.user_hook("pre-merge-commit", &format!("{WAIT}; exit 1"));
    let outcome = call_and_act(&bench, "merge.start", merge("put_aside"), || {
        bench.test.write("notes.log", WRITTEN);
    });
    assert_eq!(outcome.await, Err(ErrorCode::LocalChangesStashed));
    assert_eq!(bench.text("notes.log").as_deref(), Some(WRITTEN));
    assert_eq!(bench.test.git(&["show", "stash@{0}^3:notes.log"]), "mine");
}

/// Uno stash già applicato si riprende un'altra volta. Intanto l'utente ne ha messa in stage solo una parte.
#[tokio::test]
async fn a_version_that_only_the_stage_has_is_not_covered() {
    let test = TestRepository::with_commit();
    test.write("README.md", "first\nready\nnot yet\n");
    let bench = Bench::new(test).await;
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = json!({ "stash": bench.test.git(&["rev-parse", "stash@{0}"]) });
    bench.call("stash.apply", stash.clone()).await;
    bench.test.write("README.md", "first\nready, corrected\n");
    let files = json!({ "files": ["README.md"] });
    bench.call("stage.files", files).await;
    bench.test.write("README.md", "first\nready\nnot yet\n");
    let before = bench.picture();
    let outcome = bench.call("stash.pop", stash).await;
    assert_eq!(outcome, blocked(&["README.md"]));
    assert_eq!(bench.picture(), before);
}
