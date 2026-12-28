//! Mentre Talea unisce, qualcun altro lavora sullo stesso repository: ciò che fa non deve sparire, e l'unione non deve
//! contenere per metà ciò che promette.

use serde_json::json;
use talea_core::ErrorCode;

use super::bench::{Bench, conflicts, done, merge_topic as merge, with_conflict, with_two_stories};

/// Un hook che aspetta che esista `../go`, per esempio perché lancia le prove del progetto.
const SLOW: &str = "touch ../running; while [ ! -e ../go ]; do sleep 0.05; done";

/// Che cosa si fa dal terminale finché l'hook lavora. Poi l'hook finisce.
async fn meanwhile(bench: &Bench, work: impl FnOnce(&Bench)) {
    bench.test.wait_for("running").await;
    work(bench);
    std::fs::write(bench.test.parent().join("go"), "").unwrap();
}

/// Un commit con due file: uno era già registrato, l'altro è nuovo.
fn commit_a_fix(bench: &Bench, options: &[&str]) {
    bench.test.write("README.md", "fixed\n");
    bench.test.write("hours.txt", "hours of work\n");
    bench.terminal(&["add", "--intent-to-add", "hours.txt"]);
    let commit = ["commit", "--quiet", "--no-verify", "--message", "Fix"];
    bench.terminal(&[&commit, options].concat());
}

const ONLY: &[&str] = &["--only", "README.md", "hours.txt"];

/// Il commit c'è ancora, e nella cartella non è rimasto altro.
async fn assert_fixed(bench: &Bench, case: &str) {
    assert!(bench.subjects().contains("Fix, "), "{case}");
    assert_eq!(
        bench.text("README.md").as_deref(),
        Some("fixed\n"),
        "{case}"
    );
    let work = bench.test.git(&["show", "HEAD:hours.txt"]);
    assert_eq!(work, "hours of work", "{case}");
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "", "{case}");
    assert_eq!(bench.status().await["paused"], json!(null), "{case}");
}

/// Quando lavora `commit-msg` git ha già annunciato l'unione, e un commit dal terminale la conclude.
#[tokio::test]
async fn a_commit_from_the_terminal_is_not_taken_back() {
    let cases: [(&str, &[&str]); 2] = [("pre-merge-commit", ONLY), ("commit-msg", &["--all"])];
    for (hook, options) in cases {
        let bench = Bench::new(with_two_stories()).await;
        bench.user_hook(hook, SLOW);
        let merging = bench.try_call("merge.start", merge("keep"));
        let work = |bench: &Bench| commit_a_fix(bench, options);
        let (outcome, ()) = tokio::join!(merging, meanwhile(&bench, work));
        assert_eq!(outcome, Err(ErrorCode::GitCommandFailed), "{hook}");
        assert_fixed(&bench, hook).await;
        let has_topic = bench.text("topic.txt").is_some();
        assert_eq!(has_topic, hook == "commit-msg", "{hook}");
        assert_eq!(bench.next_undo().await, json!(null), "{hook}");
    }
}

/// Un `git pull` dal terminale, che porta il branch più avanti.
#[tokio::test]
async fn commits_received_in_the_meantime_are_not_taken_back() {
    let test = with_two_stories();
    test.git(&["switch", "--quiet", "--create", "fix"]);
    test.write("fix.txt", "fix\n");
    test.commit("Fix");
    test.git(&["switch", "--quiet", "main"]);
    let bench = Bench::new(test).await;
    bench.user_hook("pre-merge-commit", SLOW);
    let merging = bench.try_call("merge.start", merge("keep"));
    let receive = |bench: &Bench| {
        // Con i file dell'unione già in stage git non li tocca.
        bench.terminal(&["merge", "--quiet", "--ff-only", "fix"]);
    };
    let (outcome, ()) = tokio::join!(merging, meanwhile(&bench, receive));
    if bench.subjects().starts_with("Fix, ") {
        assert_eq!(outcome, Err(ErrorCode::GitCommandFailed));
        assert_eq!(bench.text("fix.txt").as_deref(), Some("fix\n"));
    } else {
        // Git non l'ha permesso, e l'unione è riuscita.
        assert_eq!(outcome, Ok(done(false)));
    }
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
}

/// Un commit creato mentre un programma lento unisce due versioni di un file.
#[tokio::test]
async fn a_commit_made_while_files_are_joined_stops_the_merge() {
    let test = with_conflict();
    test.write(".gitattributes", "shared.txt merge=slow\n");
    test.commit("Attributes");
    let bench = Bench::new(test).await;
    let global = bench.test.global_config();
    let global = global.to_str().unwrap();
    let driver = format!("sh -c '{SLOW}'");
    let settings = ["config", "--file", global, "merge.slow.driver", &driver];
    bench.test.git(&settings);
    let merging = bench.try_call("merge.start", merge("keep"));
    let work = |bench: &Bench| commit_a_fix(bench, ONLY);
    let (outcome, ()) = tokio::join!(merging, meanwhile(&bench, work));
    if outcome == Err(ErrorCode::FilesChanged) {
        assert_fixed(&bench, "a slow driver").await;
    } else {
        // Le versioni di git che uniscono da sole intanto tengono occupato lo stage: è il commit a non riuscire.
        assert_eq!(outcome, Ok(done(false)));
        assert_eq!(bench.text("hours.txt").as_deref(), Some("hours of work\n"));
    }
}

/// Gli hook possono creare dei commit dopo l'unione: Annulla non li deve lasciare indietro.
#[tokio::test]
async fn undo_does_not_leave_the_commit_of_a_hook_behind() {
    let bench = Bench::new(with_two_stories()).await;
    let script = "[ -e ../once ] || { touch ../once; echo hook > hook.txt; \
        git add hook.txt; git commit --quiet --message Hook; }";
    bench.user_hook("post-merge", script);
    assert_eq!(bench.call("merge.start", merge("keep")).await, done(false));
    assert!(bench.subjects().starts_with("Hook, Merge branch 'topic', "));
    assert_eq!(bench.next_undo().await, json!(null));
}

/// Un commit creato proprio mentre si annulla: il branch tornerebbe indietro senza.
#[tokio::test]
async fn undo_does_not_leave_a_commit_from_the_terminal_behind() {
    let bench = Bench::new(with_two_stories()).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, done(false));
    // Quando git ha già cambiato i file, e sta per spostare il branch.
    let script = r#"[ "$1" = 1 ] && [ ! -e ../once ] || exit 0
        touch ../once
        commit=$(git commit-tree -p HEAD -m Fix "HEAD^{tree}")
        git update-ref -m "commit: Fix" HEAD "$commit""#;
    bench.user_hook("post-index-change", script);
    let refused = bench.try_call("undo.last", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::FilesChanged));
    let subjects = bench.subjects();
    assert!(
        subjects.starts_with("Fix, Merge branch 'topic', "),
        "{subjects}"
    );
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
    assert_eq!(bench.text("topic.txt").as_deref(), Some("topic\n"));
}

/// Il testo di un hook non decide com'è andata.
#[tokio::test]
async fn a_hook_can_say_anything_after_a_merge() {
    let bench = Bench::new(with_two_stories()).await;
    let said =
        "echo 'Not committing merge; CONFLICT (content): Merge conflict in a' | tee /dev/stderr";
    bench.user_hook("post-merge", said);
    assert_eq!(bench.call("merge.start", merge("keep")).await, done(false));
    assert!(bench.subjects().starts_with("Merge branch 'topic', "));
}

/// Un altro programma prende lo stage proprio quando git sta per unire: git allora crede che ci siano dei conflitti, ma
/// non ha scritto nulla.
#[tokio::test]
async fn a_stage_in_use_is_not_a_conflict() {
    let bench = Bench::new(with_two_stories()).await;
    // Quando git cerca modifiche da conservare, un attimo prima di unire. O, nelle versioni che non le cercano, quando
    // ha appena scritto i file.
    let script = r#"case "$GIT_REFLOG_ACTION" in merge*)
        set -C
        if true >.git/index.lock; then
            (sleep 4; rm .git/index.lock) &
        fi
        ;;
    esac >/dev/null 2>&1"#;
    bench.user_hook("post-index-change", script);
    let before = bench.picture();
    let outcome = bench.try_call("merge.start", merge("keep")).await;
    if outcome == Ok(done(false)) {
        // Ha aspettato che l'altro finisse.
        assert!(bench.subjects().starts_with("Merge branch 'topic', "));
        assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
        return;
    }
    // Di solito si sa anche il motivo. Se intanto l'altro ha finito, git non lo racconta sempre.
    let is_known = outcome == Err(ErrorCode::RepositoryBusy);
    assert!(
        is_known || outcome == Err(ErrorCode::GitCommandFailed),
        "{outcome:?}"
    );
    assert_eq!(bench.status().await["paused"], json!(null));
    assert_eq!(bench.picture(), before);
}

/// Un programma che scrive un file qualunque, per le unioni che portano `pic.big`.
async fn with_filter(smudge: &str) -> Bench {
    let test = with_conflict();
    test.git(&["switch", "--quiet", "topic"]);
    test.write(".gitattributes", "*.big filter=huge\n");
    test.write("a.txt", "topic\n");
    test.write("pic.big", "pointer\n");
    test.write("zeta.txt", "topic\n");
    test.commit("Topic again");
    test.git(&["switch", "--quiet", "main"]);
    let bench = Bench::new(test).await;
    let global = bench.test.global_config();
    let global = global.to_str().unwrap();
    for (name, value) in [("smudge", smudge), ("clean", "cat"), ("required", "true")] {
        let name = format!("filter.huge.{name}");
        bench.test.git(&["config", "--file", global, &name, value]);
    }
    bench
}

/// Un filtro obbligatorio che non riesce, come Git LFS senza rete, mentre un altro file è in conflitto.
#[tokio::test]
async fn a_merge_written_by_half_is_not_a_conflict() {
    let bench = with_filter("exit 1").await;
    let refused = bench.refused("merge.start", merge("keep")).await;
    assert_eq!(refused, ErrorCode::GitCommandFailed);
    assert_eq!(bench.status().await["paused"], json!(null));
}

/// Qualcuno chiude il programma che scrive l'unione. Su Windows git lo crede riuscito, e registra un'unione che scarta
/// tutto ciò che arrivava.
#[tokio::test]
async fn a_merge_whose_program_is_stopped_changes_nothing() {
    for signal in ["TERM", "SEGV"] {
        let stop = format!(
            r#"[ -z "$TALEA_MERGE" ] || kill -{signal} $(cat "$TALEA_MERGE/started"); cat"#
        );
        let bench = with_filter(&stop).await;
        let before = bench.picture();
        let outcome = bench.try_call("merge.start", merge("keep")).await;
        if outcome == Ok(conflicts()) {
            // Le versioni di git che uniscono da sole non avviano nessun programma.
            return;
        }
        assert_eq!(outcome, Err(ErrorCode::GitCommandFailed), "{signal}");
        assert_eq!(bench.picture(), before, "{signal}");
        assert_eq!(bench.status().await["paused"], json!(null), "{signal}");
        assert_eq!(bench.test.read(".git/index.lock"), None, "{signal}");
    }
}
