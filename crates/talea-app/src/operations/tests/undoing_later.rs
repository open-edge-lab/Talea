//! Annulla quando nel frattempo è cambiato altro: torna indietro solo se non fa sparire nulla.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{TestRepository, write_script};

use super::bench::{Bench, with_topic};
use super::meanwhile::{WAIT, WRITTEN, call_and_act};
use super::trust::switch_to_topic;

fn readme() -> Value {
    json!({ "files": ["README.md"] })
}

/// `README.md` ha delle modifiche, e `operation` le toglie di mezzo.
async fn after(operation: &str, input: Value) -> Bench {
    let test = TestRepository::with_commit();
    test.write("README.md", "first\nmine\n");
    let bench = Bench::new(test).await;
    bench.call(operation, input).await;
    assert_eq!(bench.text("README.md").as_deref(), Some("first\n"));
    bench
}

/// Dopo uno scarto l'utente nasconde il file a git, e ci scrive i suoi dati.
#[tokio::test]
async fn hidden_changes_are_not_covered() {
    for option in ["--assume-unchanged", "--skip-worktree"] {
        let bench = after("discard.files", readme()).await;
        let hide = ["update-index", option, "README.md"];
        bench.test.git(&hide);
        bench.test.write("README.md", "password=mine\n");
        let refused = bench.refused("undo.last", json!({})).await;
        assert_eq!(refused, ErrorCode::UndoNotPossible, "{option}");
        assert_eq!(bench.text("README.md").as_deref(), Some("password=mine\n"));
    }
}

/// Un altro commit cambia lo stesso file: rimettendo quello di allora, il prossimo commit toglierebbe quella modifica.
#[tokio::test]
async fn a_newer_commit_of_the_same_file_is_not_covered() {
    let stash = json!({ "message": null });
    for (operation, input) in [("discard.files", readme()), ("stash.push", stash)] {
        let bench = after(operation, input).await;
        let stashes = bench.stashes();
        bench.test.write("README.md", "first\nfrom a colleague\n");
        bench.terminal(&["commit", "--all", "--quiet", "--message", "Colleague"]);
        let refused = bench.refused("undo.last", json!({})).await;
        assert_eq!(refused, ErrorCode::UndoNotPossible, "{operation}");
        let content = bench.text("README.md");
        assert_eq!(content.as_deref(), Some("first\nfrom a colleague\n"));
        // Da lì si possono ancora unire.
        assert_eq!(bench.stashes(), stashes);
    }
}

/// Un commit che non tocca quel file non impedisce nulla.
#[tokio::test]
async fn a_newer_commit_of_other_files_does_not_matter() {
    let bench = after("discard.files", readme()).await;
    bench.test.write("other.txt", "other\n");
    bench.terminal(&["add", "other.txt"]);
    bench.terminal(&["commit", "--quiet", "--message", "Other"]);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.text("README.md").as_deref(), Some("first\nmine\n"));
}

/// Un filtro toglie i risultati da un notebook: per git non è cambiato nulla, per l'utente una notte di calcoli.
#[tokio::test]
async fn what_a_filter_hides_is_not_covered() {
    let test = TestRepository::with_commit();
    set_filter(&test, "strip", "grep -v output", "cat");
    test.write(".gitattributes", "*.nb filter=strip\n");
    test.write("work.nb", "code\n");
    test.commit("Notebook");
    test.write("work.nb", "code\nmore code\n");
    let bench = Bench::new(test).await;
    bench.trust().await;
    let files = json!({ "files": ["work.nb"] });
    bench.call("discard.files", files).await;
    let content = "code\noutput of a night of computing\n";
    bench.test.write("work.nb", content);
    bench.refused("undo.last", json!({})).await;
    assert_eq!(bench.text("work.nb").as_deref(), Some(content));
}

/// `team.key` passa da un filtro che lo cifra con `salt`, e ha delle modifiche.
fn with_a_locked_file(salt: &str) -> TestRepository {
    let test = TestRepository::with_commit();
    let folder = test.parent().join("filters");
    let lock = format!("echo \"{salt}\"; base64");
    write_script(&folder.join("lock.sh"), &lock);
    write_script(&folder.join("unlock.sh"), "sed 1d | base64 -d");
    test.write(".gitattributes", "*.key filter=lock\n");
    // Già cifrato: il filtro ancora non c'è.
    test.write("team.key", "salt 1\ndGVhbQo=\n");
    test.commit("Key");
    let run = |name: &str| {
        let script = folder.join(name).to_string_lossy().replace('\\', "/");
        format!("sh '{script}'")
    };
    set_filter(&test, "lock", &run("lock.sh"), &run("unlock.sh"));
    std::fs::remove_file(test.work_tree().join("team.key")).unwrap();
    test.git(&["checkout", "--quiet", "team.key"]);
    assert_eq!(test.read("team.key").unwrap(), b"team\n");
    test.write("team.key", "a new key\n");
    test
}

/// Ogni volta diverso.
const RANDOM: &str = "salt $(od -An -N8 -tx1 /dev/urandom)";

/// Cifrando di nuovo il file non si ritrova la versione registrata, ma uno scarto si annulla lo stesso.
#[tokio::test]
async fn a_filter_that_never_repeats_does_not_stop_undo() {
    for salt in [RANDOM, "salt 2"] {
        let bench = Bench::new(with_a_locked_file(salt)).await;
        bench.trust().await;
        let files = json!({ "files": ["team.key"] });
        bench.call("discard.files", files).await;
        assert_eq!(bench.text("team.key").as_deref(), Some("team\n"));
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.text("team.key").as_deref(), Some("a new key\n"));
    }
}

/// Quando sono molti si confrontano a gruppi, tranne quelli con un nome che confonderebbe git.
#[tokio::test]
async fn many_files_behind_that_filter_come_back() {
    let test = with_a_locked_file(RANDOM);
    let mut names: Vec<_> = (0..21).map(|number| format!("{number}.key")).collect();
    names.push(" spaced.key".to_owned());
    let write = |content| names.iter().for_each(|name| test.write(name, content));
    write("a key\n");
    test.commit("Keys");
    write("a new key\n");
    let bench = Bench::new(test).await;
    bench.trust().await;
    bench.call("discard.files", json!({ "files": names })).await;
    bench.call("undo.last", json!({})).await;
    for name in &names {
        assert_eq!(bench.text(name).as_deref(), Some("a new key\n"), "{name}");
    }
}

/// Mentre un hook lavora l'utente lo riscrive: annullando lo scarto non deve sparire.
#[tokio::test]
async fn what_is_saved_behind_that_filter_is_not_covered() {
    let bench = Bench::new(with_a_locked_file(RANDOM)).await;
    bench.user_hook("post-checkout", WAIT);
    bench.trust().await;
    let files = json!({ "files": ["team.key"] });
    let discarded = call_and_act(&bench, "discard.files", files, || {
        bench.test.write("team.key", WRITTEN);
    });
    assert_eq!(discarded.await, Ok(Value::Null));
    let refused = bench.refused("undo.last", json!({})).await;
    assert_eq!(refused, ErrorCode::UndoNotPossible);
    assert_eq!(bench.text("team.key").as_deref(), Some(WRITTEN));
}

/// Nella configurazione dell'utente, come se lo avesse installato lui.
fn set_filter(test: &TestRepository, name: &str, clean: &str, smudge: &str) {
    let global = test.global_config();
    for (key, value) in [("clean", clean), ("smudge", smudge)] {
        let key = format!("filter.{name}.{key}");
        test.git(&["config", "--file", global.to_str().unwrap(), &key, value]);
    }
}

async fn commit(bench: &Bench, name: &str) {
    bench.test.write(name, "text\n");
    let input = json!({ "message": name, "files": [name] });
    bench.call("commit.create", input).await;
}

/// Dal terminale si torna indietro di due commit in una volta. Il passo aspetta: non si dimentica da solo.
#[tokio::test]
async fn commits_taken_back_together_wait() {
    let bench = Bench::new(TestRepository::with_commit()).await;
    for name in ["zero.txt", "one.txt", "two.txt"] {
        commit(&bench, name).await;
    }
    let last = bench.test.git(&["rev-parse", "HEAD"]);
    bench.terminal(&["reset", "--quiet", "--hard", "HEAD~2"]);
    let refused = bench.refused("undo.last", json!({})).await;
    assert_eq!(refused, ErrorCode::UndoNotPossible);
    bench.terminal(&["reset", "--quiet", "--hard", &last]);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.subjects(), "one.txt, zero.txt, First commit");
}

/// Un reset ripreso dal terminale non impedisce di annullare ciò che c'era prima.
#[tokio::test]
async fn a_reset_taken_back_does_not_stop_undo() {
    let bench = Bench::new(TestRepository::with_commit()).await;
    commit(&bench, "one.txt").await;
    let [last, first] = ["HEAD", "HEAD~1"].map(|name| bench.test.git(&["rev-parse", name]));
    bench.call("branch.reset", json!({ "commit": first })).await;
    bench.terminal(&["reset", "--quiet", "--hard", &last]);
    for _ in 0..2 {
        bench.call("undo.last", json!({})).await;
    }
    assert_eq!(bench.next_undo().await, Value::Null);
    assert_eq!(bench.subjects(), "First commit");
}

/// Un reset lascia il branch proprio dove porterebbe annullare il commit prima. Se non si può tornare indietro lo si
/// dice, e il passo resta: è l'unico modo di riavere ciò che si è scartato.
#[tokio::test]
async fn a_hard_reset_is_not_forgotten() {
    let bench = Bench::new(TestRepository::with_commit()).await;
    let first = bench.test.git(&["rev-parse", "HEAD"]);
    commit(&bench, "one.txt").await;
    bench.test.write("README.md", "a day of work\n");
    let input = json!({ "commit": first });
    bench.call("branch.reset_hard", input).await;
    bench.test.write("README.md", "something new\n");
    let refused = bench.refused("undo.last", json!({})).await;
    assert_eq!(refused, ErrorCode::UndoNotPossible);
    bench.terminal(&["restore", "README.md"]);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.text("README.md").as_deref(), Some("a day of work\n"));
    assert_eq!(bench.subjects(), "one.txt, First commit");
}

/// Il passo prima porterebbe proprio dov'è l'utente, che però ha solo cambiato branch: il commit su `topic` c'è ancora,
/// e si annulla da lì.
#[tokio::test]
async fn a_commit_on_another_branch_waits() {
    let bench = Bench::new(with_topic()).await;
    let topic = bench.test.git(&["rev-parse", "topic"]);
    bench.call("branch.switch", switch_to_topic("keep")).await;
    commit(&bench, "mine.txt").await;
    bench.terminal(&["switch", "--quiet", "main"]);
    let refused = bench.refused("undo.last", json!({})).await;
    assert_eq!(refused, ErrorCode::UndoNotPossible);
    assert_eq!(bench.next_undo().await, "commit");
    bench.terminal(&["switch", "--quiet", "topic"]);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.test.git(&["rev-parse", "topic"]), topic);
}
