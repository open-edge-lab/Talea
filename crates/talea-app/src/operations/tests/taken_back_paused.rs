//! Come `taken_back`, ma il lavoro torna mentre un'operazione è in pausa, o un attimo prima. Poi l'utente la abbandona.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::bench::{Bench, conflicts, with_conflict};
use super::meanwhile::WAIT;
use super::taken_back::{LINES, is_work_somewhere, put_work_aside, starting, with_own_files};

/// Risolti i conflitti si può riprendere uno stash, anche prima di aver concluso. Poi si cambia idea.
#[tokio::test]
async fn work_taken_back_during_a_pause_stays() {
    // `lines.txt` lo cambia anche l'operazione, senza conflitti.
    for name in ["mine.txt", "lines.txt"] {
        for operation in ["merge.start", "commit.cherry_pick", "rebase.start"] {
            let case = format!("{operation}, {name}");
            let test = with_conflict();
            let lines = format!("{LINES}h\n");
            test.write("mine.txt", &lines);
            test.write("lines.txt", &lines);
            test.commit("Mine");
            test.git(&["switch", "--quiet", "topic"]);
            test.write("lines.txt", &lines.replace('a', "TOPIC"));
            test.git(&["add", "lines.txt"]);
            test.git(&["commit", "--quiet", "--amend", "--no-edit"]);
            test.git(&["switch", "--quiet", "main"]);
            // Le due versioni di `lines.txt` hanno una storia in comune.
            put_work_aside(&test, name);
            let bench = Bench::new(test).await;
            let subjects = bench.subjects();
            let (input, _) = starting(&bench, operation);
            assert_eq!(bench.call(operation, input).await, conflicts(), "{case}");
            for conflicted in ["shared.txt", "lines.txt"] {
                bench.test.write(conflicted, &lines);
                bench.terminal(&["add", conflicted]);
            }
            bench.terminal(&["stash", "pop"]);
            bench.terminal(&["add", "--all"]);
            bench.call("paused.abort", json!({})).await;
            assert_eq!(bench.status().await["paused"], Value::Null, "{case}");
            assert_eq!(bench.subjects(), subjects, "{case}");
            assert!(is_work_somewhere(&bench, name), "{case}");
        }
    }
}

/// Un rebase dal terminale si ferma fra un commit e l'altro, perché le prove non passano: non sta applicando nulla, e
/// tutto ciò che è in stage è dell'utente.
#[tokio::test]
async fn work_taken_back_between_two_commits_stays() {
    let test = with_own_files();
    put_work_aside(&test, "both.txt");
    let bench = Bench::new(test).await;
    let subjects = bench.subjects();
    bench.terminal(&["rebase", "--exec", "exit 1", "topic"]);
    assert_eq!(bench.status().await["paused"]["kind"], "rebase");
    bench.terminal(&["stash", "pop"]);
    bench.terminal(&["add", "--all"]);
    bench.call("paused.abort", json!({})).await;
    assert_eq!(bench.status().await["paused"], Value::Null);
    assert_eq!(bench.subjects(), subjects);
    assert!(is_work_somewhere(&bench, "both.txt"));
}

/// Un'unione avviata dal terminale: lo stash torna mentre lavora l'hook, e solo dopo git scrive di essersi fermato.
/// `both.txt` lo hanno cambiato i due branch, senza conflitti.
#[tokio::test]
async fn work_taken_back_before_the_pause_stays() {
    for name in ["mine.txt", "both.txt"] {
        let test = with_own_files();
        test.write("both.txt", &format!("{LINES}h\n").replace('d', "MAIN"));
        test.commit("Middle");
        test.git(&["switch", "--quiet", "topic"]);
        test.write("both.txt", &format!("{LINES}h\n").replace('a', "TOPIC"));
        test.commit("Beginning");
        test.git(&["switch", "--quiet", "main"]);
        put_work_aside(&test, name);
        let bench = Bench::new(test).await;
        let subjects = bench.subjects();
        bench.user_hook("pre-merge-commit", &format!("{WAIT}; exit 1"));
        std::thread::scope(|scope| {
            scope.spawn(|| bench.terminal(&["merge", "--no-edit", "topic"]));
            while !bench.test.parent().join("running").exists() {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            bench.terminal(&["stash", "pop"]);
            std::fs::write(bench.test.parent().join("written"), "").unwrap();
        });
        bench.terminal(&["add", "--all"]);
        assert_eq!(bench.status().await["paused"]["kind"], "merge", "{name}");
        bench.call("paused.abort", json!({})).await;
        assert_eq!(bench.status().await["paused"], Value::Null, "{name}");
        assert_eq!(bench.subjects(), subjects, "{name}");
        assert!(is_work_somewhere(&bench, name), "{name}");
        // Ciò che ha portato l'unione se n'è andato.
        assert_eq!(bench.text("topic.txt"), None, "{name}");
    }
}

/// Con i riferimenti in tabelle git non lascia nessuna data da confrontare.
#[tokio::test]
async fn work_taken_back_with_references_in_tables_stays() {
    let test = TestRepository::unborn_with_tables();
    let commit = |name: &str, content: &str| {
        test.write(name, content);
        test.commit(name);
    };
    commit("shared.txt", "a\n");
    commit("mine.txt", &format!("{LINES}h\n"));
    test.git(&["switch", "--quiet", "--create", "topic"]);
    commit("shared.txt", "TOPIC\n");
    test.git(&["switch", "--quiet", "main"]);
    commit("shared.txt", "MAIN\n");
    put_work_aside(&test, "mine.txt");
    let bench = Bench::new(test).await;
    bench.terminal(&["merge", "topic"]);
    bench.test.write("shared.txt", "both\n");
    bench.terminal(&["add", "shared.txt"]);
    bench.terminal(&["stash", "pop"]);
    bench.terminal(&["add", "--all"]);
    assert_eq!(bench.status().await["paused"]["kind"], "merge");
    bench.call("paused.abort", json!({})).await;
    assert_eq!(bench.status().await["paused"], Value::Null);
    assert!(is_work_somewhere(&bench, "mine.txt"));
}

/// Con `rebase.backend=apply` git scrive quale commit applica prima di unire le due versioni.
#[tokio::test]
async fn a_commit_joined_by_the_older_kind_of_rebase_can_be_skipped() {
    let test = with_conflict();
    let lines = format!("{LINES}h\n");
    test.git(&["switch", "--quiet", "topic"]);
    test.write("both.txt", &lines);
    test.commit("Both");
    test.git(&["branch", "--force", "side"]);
    test.write("both.txt", &lines.replace('a', "TOPIC"));
    test.commit("Beginning");
    test.git(&["switch", "--quiet", "--create", "work", "side"]);
    test.write("both.txt", &lines.replace('h', "WORK"));
    test.write("shared.txt", "WORK\n");
    test.commit("Both files");
    test.write("last.txt", "last\n");
    test.commit("Last");
    let bench = Bench::new(test).await;
    bench.terminal(&["-c", "rebase.backend=apply", "rebase", "main"]);
    // Il primo commit è quello di `topic`, che va in conflitto anche lui.
    while bench.status().await["paused"]["kind"] == "rebase" {
        let outcome = bench.call("paused.skip", json!({})).await;
        assert!(
            ["done", "conflicts"].contains(&outcome["kind"].as_str().unwrap()),
            "{outcome}"
        );
    }
    assert_eq!(bench.text("last.txt").as_deref(), Some("last\n"));
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
}
