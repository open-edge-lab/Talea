//! File registrati con i fine riga di Windows, come succedeva una volta, e `core.autocrlf` che nei commit li vorrebbe
//! di Unix. Leggendone uno dal disco git lo registrerebbe in un altro modo: non per questo lo ha scritto l'utente.

use serde_json::json;
use talea_testkit::TestRepository;

use super::bench::{Bench, merge_topic as merge, rebase_topic as rebase, side};
use super::pulling::{lines, team};

fn with_windows_lines() -> TestRepository {
    let test = TestRepository::with_commit();
    test.git(&["config", "core.autocrlf", "false"]);
    test.write("shared.txt", "a\r\nb\r\nc\r\n");
    test.write("zeta.txt", "a\r\nb\r\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\r\nb\r\nc\r\n");
    test.write("zeta.txt", "TOPIC\r\nb\r\n");
    test.write("topic.txt", "topic\r\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("main.txt", "main\r\n");
    test.commit("Main");
    test.git(&["config", "core.autocrlf", "true"]);
    test
}

/// La seconda volta l'operazione deve arrivare allo stesso punto: niente è rimasto d'intralcio.
#[tokio::test]
async fn a_refused_operation_leaves_nothing() {
    for operation in ["merge.start", "commit.cherry_pick", "rebase.start"] {
        let bench = Bench::new(with_windows_lines()).await;
        let topic = bench.test.git(&["rev-parse", "topic"]);
        let (input, hook) = match operation {
            "merge.start" => (merge("keep"), "pre-merge-commit"),
            "rebase.start" => (rebase("keep"), "prepare-commit-msg"),
            _ => (
                json!({ "commit": topic, "localChanges": "keep" }),
                "prepare-commit-msg",
            ),
        };
        bench.user_hook(hook, "echo no >&2; exit 1");
        let before = bench.picture();
        let first = bench.try_call(operation, input.clone()).await;
        assert_eq!(bench.picture(), before, "{operation}: {first:?}");
        let second = bench.try_call(operation, input).await;
        assert_eq!(second, first, "{operation}");
        assert_eq!(bench.trashed(), "", "{operation}");
    }
}

/// Un altro programma tiene aperto l'ultimo file, e git si ferma dopo aver già scritto gli altri.
#[cfg(windows)]
#[tokio::test]
async fn a_file_in_use_leaves_everything_as_it_was() {
    for operation in ["branch.switch", "merge.start"] {
        let bench = Bench::new(with_windows_lines()).await;
        let input = match operation {
            "merge.start" => merge("keep"),
            _ => json!({ "name": "topic", "localChanges": "keep" }),
        };
        let before = bench.picture();
        let held = bench.hold("zeta.txt");
        bench.try_call(operation, input).await.unwrap_err();
        drop(held);
        assert_eq!(bench.picture(), before, "{operation}");
    }
}

/// Mettendo da parte una riga sola non deve sembrare cambiato tutto il file: se no si scontrerebbe con ciò che ha fatto
/// un collega altrove, e scegliendo la propria versione il suo lavoro sparirebbe.
#[tokio::test]
async fn only_the_changed_lines_are_put_aside() {
    let windows = |changed: &[(usize, &str)]| lines(changed).replace('\n', "\r\n");
    for (setting, value) in [
        ("core.autocrlf", "true"),
        ("core.autocrlf", "input"),
        ("core.attributesFile", "../attributes"),
    ] {
        for is_clashing in [false, true] {
            let case = format!("{setting}={value}, clashing: {is_clashing}");
            let team = team().await;
            let bench = &team.bench;
            team.colleague_sends("shared.txt", &windows(&[]));
            assert_eq!(team.pull("merge").await["kind"], "done", "{case}");
            let attributes = bench.test.parent().join("attributes");
            std::fs::write(attributes, "* text=auto\n").unwrap();
            bench.test.git(&["config", setting, value]);

            let line = if is_clashing { 9 } else { 12 };
            let theirs = [(2, "THEIRS"), (9, "THEIRS")];
            team.colleague_sends("shared.txt", &windows(&theirs));
            bench.test.write("shared.txt", &windows(&[(line, "MINE")]));
            let outcome = team.pull("merge").await;
            let expected = if is_clashing {
                assert_eq!(outcome["kind"], "conflicts", "{case}");
                bench.call("conflict.choose", side("theirs")).await;
                windows(&[(2, "THEIRS"), (9, "MINE")])
            } else {
                assert_eq!(outcome["kind"], "done", "{case}: {outcome}");
                windows(&[(2, "THEIRS"), (9, "THEIRS"), (12, "MINE")])
            };
            let now = bench.text("shared.txt").unwrap();
            let same = |text: &str| text.replace("\r\n", "\n");
            assert_eq!(same(&now), same(&expected), "{case}");
        }
    }
}
