//! Un invio che qualcuno non permette, o che la rete interrompe.

use std::time::Duration;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{Mischief, write_script};

use super::{Team, commit, head, sent, team};

async fn refused(team: &Team) -> ErrorCode {
    let input = json!({ "withTags": false });
    team.bench.try_call("push.branch", input).await.unwrap_err()
}

/// Come un branch protetto di GitHub o GitLab.
#[tokio::test]
async fn the_server_explains_why_it_does_not_want() {
    let team = team().await;
    let bench = &team.bench;
    let before = team.in_remote("refs/heads/main");
    commit(&bench.test, "one.txt");
    let hook = team.server.repository("team.git").join("hooks/pre-receive");
    write_script(
        &hook,
        "echo 'main is protected: open a pull request'; exit 1",
    );
    let outcome = team.push().await;
    assert_eq!(outcome["kind"], "rejected");
    let output = outcome["output"].as_str().unwrap();
    assert!(
        output.starts_with("main is protected: open a pull request\n"),
        "{output}"
    );
    assert_eq!(team.in_remote("refs/heads/main"), before);
    std::fs::remove_file(hook).unwrap();
    assert_eq!(team.push().await, sent("main", Some(1), 0));
}

/// Un hook dell'utente fa le prove prima di inviare.
#[tokio::test]
async fn a_hook_stops_everything_before_sending() {
    let team = team().await;
    let bench = &team.bench;
    let before = team.in_remote("refs/heads/main");
    commit(&bench.test, "one.txt");
    bench.user_hook("pre-push", "echo '2 tests failed' >&2; exit 1");
    let outcome = team.push().await;
    let expected = json!({ "kind": "refused", "output": "2 tests failed" });
    assert_eq!(outcome, expected);
    assert_eq!(team.in_remote("refs/heads/main"), before);
    bench.user_hook("pre-push", "exit 0");
    assert_eq!(team.push().await["kind"], "done");
}

/// Con Git LFS è un hook a inviare i file grandi: senza, i colleghi riceverebbero dei segnaposto.
#[tokio::test]
async fn hooks_of_the_repository_must_be_trusted_first() {
    let team = team().await;
    let bench = &team.bench;
    commit(&bench.test, "one.txt");
    let requests = team.server.requests().len();
    let hook = bench.test.work_tree().join(".git/hooks/pre-push");
    write_script(&hook, "touch ../sent");
    assert_eq!(refused(&team).await, ErrorCode::ProgramsNotTrusted);
    assert_eq!(team.server.requests().len(), requests);
    let place = bench.test.parent().join("sent");
    assert!(!place.exists());
    bench.trust().await;
    assert_eq!(team.push().await["kind"], "done");
    assert!(place.exists());
}

/// Finché la rete non c'è non cambia nulla. Se cade alla fine non si sa com'è andata: riprovando si scopre.
#[tokio::test]
async fn a_connection_that_falls_can_be_tried_again() {
    for (mischief, expected) in [
        (Mischief::Refuses(500), ErrorCode::RemoteUnreachable),
        (Mischief::Refuses(403), ErrorCode::AccessDenied),
        (Mischief::Refuses(404), ErrorCode::RemoteNotFound),
        (Mischief::FallsBeforeAnswering, ErrorCode::RemoteUnreachable),
    ] {
        let team = team().await;
        let bench = &team.bench;
        commit(&bench.test, "one.txt");
        bench.test.write("shared.txt", "mine\n");
        let before = bench.picture();
        team.server.misbehave(mischief.clone());
        assert_eq!(refused(&team).await, expected, "{mischief:?}");
        assert_eq!(bench.picture(), before, "{mischief:?}");
        team.server.misbehave(Mischief::None);
        let kind = team.push().await["kind"].clone();
        assert!(
            kind == "done" || kind == "up_to_date",
            "{mischief:?}: {kind}"
        );
        assert_eq!(team.in_remote("refs/heads/main"), head(bench));
        assert_eq!(team.known(), head(bench), "{mischief:?}");
    }
}

/// Un invio lungo si vede e si può fermare. Intanto si continua a lavorare.
#[tokio::test]
async fn sending_can_be_stopped() {
    let team = team().await;
    let bench = &team.bench;
    let numbers = (0..60_000_u32).map(|number| number.wrapping_mul(2_654_435_761).to_string());
    bench
        .test
        .write("large.txt", &numbers.collect::<Vec<_>>().join("\n"));
    bench.test.commit("Large");
    let before = team.in_remote("refs/heads/main");
    bench.user_hook("pre-push", "touch ../running; sleep 20");
    let stopping = async {
        bench.test.wait_for("running").await;
        let activity: Value = bench.call("network.read", json!({})).await;
        assert_eq!(activity["operation"], "push.branch");
        bench.test.write("shared.txt", "mine\n");
        let input = json!({ "message": "Meanwhile", "files": ["shared.txt"] });
        assert_eq!(bench.call("commit.create", input).await["kind"], "created");
        bench.call("network.interrupt", json!({})).await;
    };
    let started = std::time::Instant::now();
    let (code, ()) = tokio::join!(refused(&team), stopping);
    assert_eq!(code, ErrorCode::ChangeInterrupted);
    assert!(started.elapsed() < Duration::from_secs(19));
    assert_eq!(team.in_remote("refs/heads/main"), before);
    bench.user_hook("pre-push", "exit 0");
    assert_eq!(team.push().await, sent("main", Some(2), 0));
}
