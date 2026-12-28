//! Gli strumenti di un team: hook che reinstallano le dipendenze o rifiutano, file grandi tenuti altrove, submodule,
//! nomi che cambiano solo nelle maiuscole. Il lavoro in corso deve tornare, qualunque cosa facciano.

use serde_json::{Value, json};
use talea_testkit::{TestRepository, write_script};

use super::{Team, lines, undo};
use crate::operations::tests::bench::Bench;

/// Come `npm install` dopo aver ricevuto: riscrive un file registrato, e una cartella ignorata.
const INSTALL: &str =
    "echo installed > packages.lock; mkdir -p modules; echo one > modules/one.env";

async fn with_packages() -> Team {
    let test = TestRepository::with_commit();
    for name in ["shared.txt", "other.txt"] {
        test.write(name, &lines(&[]));
    }
    test.write("packages.lock", "old\n");
    test.write(".gitignore", "*.env\n");
    test.commit("Second");
    Team::sharing(test).await
}

/// Le parole che devono restare, nella cartella o in uno stash.
fn is_somewhere(bench: &Bench, name: &str, word: &str) -> bool {
    let stashed = (0..bench.stashes()).any(|number| {
        let place = format!("stash@{{{number}}}");
        let found = bench.test.git(&["ls-tree", "-r", "--name-only", &place]);
        let place = format!("{place}:{name}");
        found.lines().any(|file| file == name) && bench.test.git(&["show", &place]).contains(word)
    });
    stashed || bench.text(name).is_some_and(|text| text.contains(word))
}

#[tokio::test]
async fn dependencies_installed_after_a_pull_do_not_cover_my_work() {
    for (way, hook) in [("merge", "post-merge"), ("rebase", "post-rewrite")] {
        for has_own_lock in [false, true] {
            let case = format!("{way}, own lock: {has_own_lock}");
            let team = with_packages().await;
            let bench = &team.bench;
            if way == "rebase" {
                bench.test.write("mine.txt", "mine\n");
                bench.test.commit("Mine");
            }
            team.colleague.write("packages.lock", "theirs\n");
            team.colleague_sends("shared.txt", &lines(&[(11, "THEIRS")]));
            bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
            if has_own_lock {
                bench.test.write("packages.lock", "WORK\n");
            }
            bench.user_hook(hook, INSTALL);
            let outcome = bench.try_call(&format!("pull.{way}"), json!({})).await;
            println!("{case}: {outcome:?}");
            let kind = outcome.unwrap()["kind"].clone();
            assert!(kind == "done" || kind == "conflicts", "{case}: {kind}");
            assert!(is_somewhere(bench, "shared.txt", "WORK"), "{case}");
            assert!(
                bench.text("shared.txt").unwrap().contains("THEIRS"),
                "{case}"
            );
            assert!(
                !has_own_lock || is_somewhere(bench, "packages.lock", "WORK"),
                "{case}"
            );
            assert_eq!(
                bench.text("modules/one.env").as_deref(),
                Some("one\n"),
                "{case}"
            );
        }
    }
}

/// Le prove del team non passano sul risultato: non è cambiato nulla, e si può riprovare.
#[tokio::test]
async fn a_hook_that_refuses_the_joined_result_changes_nothing() {
    let team = with_packages().await;
    let bench = &team.bench;
    bench.test.write("mine.txt", "mine\n");
    bench.test.commit("Mine");
    team.colleague_sends("shared.txt", &lines(&[(11, "THEIRS")]));
    bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
    bench.test.write("new.txt", "WORK\n");
    team.fetch().await;
    let before = bench.picture();
    bench.user_hook("pre-merge-commit", "echo 'the tests fail' >&2; exit 1");
    let refused = team.pull("merge").await;
    assert_eq!(refused["kind"], "refused");
    assert!(
        refused["output"]
            .as_str()
            .unwrap()
            .contains("the tests fail")
    );
    assert_eq!(bench.picture(), before);
    bench.user_hook("pre-merge-commit", "exit 0");
    assert_eq!(team.pull("merge").await["kind"], "done");
    let joined = lines(&[(2, "WORK"), (11, "THEIRS")]);
    assert_eq!(bench.text("shared.txt").unwrap(), joined);
    undo(bench).await;
    assert_eq!(bench.picture(), before);
}

/// Come Git LFS: nei commit c'è solo un segnaposto, e il contenuto sta in una cartella.
fn keep_elsewhere(test: &TestRepository, store: &str) {
    let programs = test.parent().join("programs");
    // Se riceve già un segnaposto, lo lascia com'è.
    let clean = "t=$(mktemp); cat > \"$t\"; if grep -q '^pointer ' \"$t\"; then cat \"$t\"; else \
        h=$(git hash-object --no-filters --stdin < \"$t\"); mkdir -p \"$STORE\"; \
        cp \"$t\" \"$STORE/$h\"; echo \"pointer $h\"; fi; rm \"$t\"";
    let smudge = "read -r word h; cat \"$STORE/$h\"";
    let global = test.global_config();
    let global = global.to_str().unwrap();
    for (name, script) in [("clean", clean), ("smudge", smudge)] {
        let program = programs.join(name);
        write_script(&program, &format!("STORE='{store}'; {script}"));
        let program = program.to_str().unwrap().replace('\\', "/");
        let key = format!("filter.elsewhere.{name}");
        test.git(&["config", "--file", global, &key, &format!("\"{program}\"")]);
    }
}

#[tokio::test]
async fn large_files_kept_elsewhere_come_back_whole() {
    let test = TestRepository::with_commit();
    let store = test.parent().join("store");
    let store = store.to_str().unwrap().replace('\\', "/");
    keep_elsewhere(&test, &store);
    test.write(".gitattributes", "*.big filter=elsewhere\n");
    for name in ["one.big", "two.big"] {
        test.write(name, "at first\n");
    }
    test.commit("Large");
    let team = Team::sharing(test).await;
    let bench = &team.bench;
    keep_elsewhere(&team.colleague, &store);
    bench.trust().await;
    // Uno lo cambiamo tutti e due, l'altro solo io.
    team.colleague_sends("one.big", "THEIRS\n");
    bench.test.write("one.big", "WORK one\n");
    bench.test.write("two.big", "WORK two\n");
    team.fetch().await;
    let before = bench.picture();
    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    assert_eq!(bench.text("two.big").as_deref(), Some("WORK two\n"));
    // Del segnaposto l'utente non deve accorgersi.
    let choice = json!({ "path": "one.big", "side": "theirs" });
    bench.call("conflict.choose", choice).await;
    assert_eq!(bench.text("one.big").as_deref(), Some("WORK one\n"));
    assert_eq!(
        bench.call("paused.continue", json!({})).await["kind"],
        "done"
    );
    undo(bench).await;
    assert_eq!(bench.picture(), before);
}

/// Un collega aggiorna un submodule: nella cartella resta dov'era, con le modifiche che ci ho fatto.
#[tokio::test]
async fn a_submodule_moved_by_a_colleague_keeps_my_changes() {
    let test = TestRepository::with_commit();
    test.write("shared.txt", &lines(&[]));
    test.commit("Second");
    let allow = ["-c", "protocol.file.allow=always"];
    let add = ["submodule", "--quiet", "add", "./", "module"];
    test.git(&[&allow[..], &add].concat());
    test.commit("Submodule");
    let older = test.git(&["rev-parse", "HEAD~1"]);
    let team = Team::sharing(test).await;
    let bench = &team.bench;
    let entry = format!("160000,{older},module");
    team.colleague.git(&["update-index", "--cacheinfo", &entry]);
    team.colleague
        .write("shared.txt", &lines(&[(11, "THEIRS")]));
    team.colleague.git(&["add", "shared.txt"]);
    team.colleague
        .git(&["commit", "--quiet", "--message", "Theirs"]);
    team.colleague.git(&["push", "--quiet", "origin", "main"]);
    bench.test.write("module/README.md", "WORK\n");
    bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
    team.fetch().await;
    let before = bench.picture();
    assert_eq!(team.pull("merge").await["kind"], "done");
    let registered = bench.test.git(&["rev-parse", "HEAD:module"]);
    assert_eq!(registered, older);
    assert_eq!(bench.text("module/README.md").as_deref(), Some("WORK\n"));
    let joined = lines(&[(2, "WORK"), (11, "THEIRS")]);
    assert_eq!(bench.text("shared.txt").unwrap(), joined);
    undo(bench).await;
    assert_eq!(bench.picture(), before);
}

/// `readme.txt` diventa `Readme.txt`: su Windows e macOS è lo stesso file, che sto cambiando.
#[tokio::test]
async fn a_name_that_only_changes_case_keeps_my_work() {
    for way in ["merge", "rebase"] {
        for is_new_line_near in [false, true] {
            let case = format!("{way}, near: {is_new_line_near}");
            let team = super::team().await;
            let bench = &team.bench;
            bench.test.write("mine.txt", "mine\n");
            bench.test.commit("Mine");
            team.colleague.git(&["mv", "shared.txt", "Shared.txt"]);
            let theirs = if is_new_line_near { 2 } else { 11 };
            team.colleague_sends("Shared.txt", &lines(&[(theirs, "THEIRS")]));
            bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
            team.fetch().await;
            let before = bench.picture();
            let outcome: Value = team.pull(way).await;
            println!("{case}: {outcome}");
            assert!(
                is_somewhere(bench, "Shared.txt", "WORK")
                    || is_somewhere(bench, "shared.txt", "WORK"),
                "{case}"
            );
            if outcome["kind"] == "conflicts" {
                bench.call("paused.abort", json!({})).await;
            } else {
                undo(bench).await;
            }
            assert_eq!(bench.picture(), before, "{case}");
        }
    }
}
