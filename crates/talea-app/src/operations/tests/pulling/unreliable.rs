//! Un pull con del lavoro in corso, mentre la rete fa i capricci: finché non è arrivato tutto non cambia nulla, e poi
//! si riprova.

use std::time::Duration;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::Mischief;

use super::{Team, lines, undo};
use crate::operations::tests::bench::Bench;

/// Un file abbastanza grande da fermare la rete a metà.
fn large(author: &str) -> String {
    numbers(author, 20_000)
}

fn numbers(author: &str, count: u32) -> String {
    let numbers = (0..count).map(|number| number.wrapping_mul(2_654_435_761).to_string());
    format!("{author}\n{}\n", numbers.collect::<Vec<_>>().join("\n"))
}

/// Un po' di tutto: un commit che il collega non ha, un file in stage e poi ricambiato, uno nuovo.
async fn busy() -> Team {
    let team = super::team().await;
    let bench = &team.bench;
    bench.test.write("mine.txt", "mine\n");
    bench.test.commit("Mine");
    team.colleague.write("large.txt", &large("theirs"));
    team.colleague_sends("shared.txt", &lines(&[(11, "THEIRS")]));
    bench.test.write("shared.txt", &lines(&[(2, "STAGED")]));
    bench.test.git(&["add", "shared.txt"]);
    let work = lines(&[(2, "STAGED"), (5, "WORK")]);
    bench.test.write("shared.txt", &work);
    bench.test.write("new.txt", "WORK\n");
    team
}

/// Il lavoro è tornato, sopra a ciò che è arrivato.
fn is_joined(bench: &Bench) {
    let joined = lines(&[(2, "STAGED"), (5, "WORK"), (11, "THEIRS")]);
    assert_eq!(bench.text("shared.txt").unwrap(), joined);
    assert_eq!(bench.text("new.txt").as_deref(), Some("WORK\n"));
    assert_eq!(bench.text("large.txt").unwrap(), large("theirs"));
    assert_eq!(bench.stashes(), 0);
}

fn slow() -> Mischief {
    Mischief::IsSlow {
        bytes: 4000,
        pause: Duration::from_millis(50),
    }
}

/// Aspetta che i dati comincino ad arrivare.
async fn until_it_moves(bench: &Bench) {
    for _ in 0..600 {
        let activity = bench.call("network.read", json!({})).await;
        if activity["transfer"]["percent"].as_u64() > Some(0) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("nothing arrives");
}

#[tokio::test]
async fn a_connection_that_falls_changes_nothing() {
    let troubles = [
        (Mischief::FallsAfter(60), ErrorCode::RemoteUnreachable),
        (Mischief::FallsAfter(50_000), ErrorCode::RemoteUnreachable),
        (Mischief::FallsBeforeAnswering, ErrorCode::RemoteUnreachable),
        (Mischief::Refuses(500), ErrorCode::RemoteUnreachable),
        (Mischief::Refuses(403), ErrorCode::AccessDenied),
        (Mischief::Refuses(404), ErrorCode::RemoteNotFound),
    ];
    let team = busy().await;
    let bench = &team.bench;
    let before = bench.picture();
    for (mischief, expected) in troubles {
        team.server.misbehave(mischief.clone());
        for way in ["merge", "rebase"] {
            let refused = team.pull_refused(way).await;
            assert_eq!(refused, expected, "{mischief:?}, {way}");
            assert_eq!(bench.picture(), before, "{mischief:?}, {way}");
        }
    }
    team.server.misbehave(Mischief::None);
    team.fetch().await;
    let before = bench.picture();
    for way in ["merge", "rebase"] {
        assert_eq!(team.pull(way).await["kind"], "done", "{way}");
        is_joined(bench);
        undo(bench).await;
        assert_eq!(bench.picture(), before, "{way}");
    }
}

#[tokio::test]
async fn a_pull_stopped_while_it_downloads_changes_nothing() {
    let team = busy().await;
    let bench = &team.bench;
    // Così lunga che non fa in tempo a finire, nemmeno se il computer è occupato.
    team.colleague_sends("larger.txt", &numbers("theirs", 60_000));
    let before = bench.picture();
    team.server.misbehave(Mischief::IsSlow {
        bytes: 4000,
        pause: Duration::from_millis(100),
    });
    let stopping = async {
        until_it_moves(bench).await;
        bench.call("network.interrupt", json!({})).await;
    };
    let (outcome, ()) = tokio::join!(bench.try_call("pull.merge", json!({})), stopping);
    assert_eq!(outcome, Err(ErrorCode::ChangeInterrupted));
    assert_eq!(bench.picture(), before);
    team.server.misbehave(Mischief::None);
    assert_eq!(team.pull("merge").await["kind"], "done");
    is_joined(bench);
}

/// Una rete lenta non ferma chi lavora: ciò che fa nel frattempo vale come ciò che aveva già fatto.
#[tokio::test]
async fn work_goes_on_while_a_pull_downloads() {
    for way in ["merge", "rebase"] {
        let team = busy().await;
        let bench = &team.bench;
        team.server.misbehave(slow());
        let working = async {
            until_it_moves(bench).await;
            bench.test.write("other.txt", &lines(&[(2, "LATER")]));
            let commit = json!({ "message": "Later", "files": ["other.txt"] });
            // In stage c'è già una versione di `shared.txt`, che deve restarci.
            bench
                .call("unstage.files", json!({ "files": ["shared.txt"] }))
                .await;
            assert_eq!(bench.call("commit.create", commit).await["kind"], "created");
            bench.test.write("third.txt", &lines(&[(2, "LATER")]));
        };
        let operation = format!("pull.{way}");
        let (outcome, ()) = tokio::join!(bench.call(&operation, json!({})), working);
        assert_eq!(outcome["kind"], "done", "{way}");
        is_joined(bench);
        assert!(bench.subjects().contains("Later"), "{way}");
        assert_eq!(bench.text("other.txt").unwrap(), lines(&[(2, "LATER")]));
        assert_eq!(bench.text("third.txt").unwrap(), lines(&[(2, "LATER")]));
    }
}

/// Nel frattempo si è passati a un altro branch: lì non va unito nulla.
#[tokio::test]
async fn another_branch_is_left_alone() {
    let team = busy().await;
    let bench = &team.bench;
    let switch = json!({ "name": "aside", "start": bench.test.git(&["rev-parse", "HEAD"]), "switch": "keep" });
    team.server.misbehave(slow());
    let switching = async {
        until_it_moves(bench).await;
        assert_eq!(bench.call("branch.create", switch).await["kind"], "done");
        bench.picture().split_off(1)
    };
    let (outcome, before) = tokio::join!(bench.call("pull.merge", json!({})), switching);
    assert_eq!(outcome, json!({ "kind": "branch_changed" }));
    // I riferimenti cambiano: il remoto è stato scaricato.
    assert_eq!(bench.picture().split_off(1), before);
}

/// Un collega invia ancora, proprio mentre Talea sta scaricando: quel commit arriva la volta dopo.
#[tokio::test]
async fn what_is_sent_meanwhile_arrives_the_next_time() {
    let team = busy().await;
    let bench = &team.bench;
    let (tell, answer) = std::sync::mpsc::channel();
    let commands = team.colleague.variables();
    let folder = team.colleague.work_tree().to_owned();
    team.colleague.write("again.txt", "theirs\n");
    team.colleague.commit("Again");
    team.server.meanwhile(move || {
        let mut git = std::process::Command::new("git");
        let git = git.args(["push", "--quiet", "origin", "main"]);
        let status = git.current_dir(folder).envs(commands).status();
        tell.send(status.unwrap().success()).unwrap();
    });
    assert_eq!(team.pull("merge").await["kind"], "done");
    is_joined(bench);
    assert!(answer.recv().unwrap());
    let is_there = bench.text("again.txt").is_some();
    let outcome: Value = team.pull("merge").await;
    assert_eq!(
        outcome["kind"],
        if is_there { "up_to_date" } else { "done" }
    );
    is_joined(bench);
    assert_eq!(bench.text("again.txt").as_deref(), Some("theirs\n"));
}
