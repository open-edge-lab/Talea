//! Lavoro in rete: si segue, si ferma e non fa aspettare nessuno.

use std::time::Duration;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{Mischief, TestRepository};

use super::bench::Bench;
use super::team::Team;

const BY_ITSELF: fn() -> Value = || json!({ "remote": null, "isAutomatic": true });

/// Aspetta che il lavoro in rete arrivi a un certo punto.
async fn until(bench: &Bench, is_reached: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..600 {
        let activity = bench.call("network.read", json!({})).await;
        if is_reached(&activity) {
            return activity;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the network never got there");
}

#[tokio::test]
async fn remotes_are_listed_without_passwords() {
    let test = TestRepository::with_commit();
    let bench = Bench::new(test).await;
    let none = json!({ "remotes": [], "current": null, "sending": null, "leftOut": [] });
    assert_eq!(bench.call("remote.list", json!({})).await, none);
    let refused = bench.try_call(
        "remote.fetch",
        json!({ "remote": null, "isAutomatic": false }),
    );
    assert_eq!(refused.await, Err(ErrorCode::RemoteUnknown));

    let url = "https://me:secret@example.com/a.git";
    bench.test.git(&["remote", "add", "fork", "../fork"]);
    bench.test.git(&["remote", "add", "origin", url]);
    bench.test.git(&["config", "branch.main.remote", "fork"]);
    let known = bench.call("remote.list", json!({})).await;
    assert_eq!(known["current"], "fork");
    assert_eq!(known["remotes"][1]["url"], "https://***@example.com/a.git");
    assert_eq!(known["remotes"].as_array().unwrap().len(), 2);
    assert_eq!(known["sending"], Value::Null);
    let send_elsewhere = ["config", "branch.main.pushRemote", "origin"];
    bench.test.git(&send_elsewhere);
    let known = bench.call("remote.list", json!({})).await;
    assert_eq!(
        (&known["current"], &known["sending"]),
        (&json!("fork"), &json!("origin"))
    );
}

/// Finché un hook lavora il commit occupa il repository, ma non la rete.
#[tokio::test]
async fn a_fetch_does_not_wait_for_a_commit() {
    let team = Team::sharing(TestRepository::with_commit()).await;
    let bench = &team.bench;
    bench.user_hook(
        "pre-commit",
        "touch ../running; while [ ! -e ../go ]; do sleep 0.05; done",
    );
    bench.test.write("README.md", "mine\n");
    team.colleague_sends("theirs.txt", "theirs\n");
    let before = team.known();
    let commit = bench.call(
        "commit.create",
        json!({ "message": "Mine", "files": ["README.md"] }),
    );
    let fetching = async {
        bench.test.wait_for("running").await;
        assert_eq!(team.fetch().await, "done");
        assert_ne!(team.known(), before);
        std::fs::write(bench.test.parent().join("go"), "").unwrap();
    };
    let (outcome, ()) = tokio::join!(commit, fetching);
    assert_eq!(outcome["kind"], "created");
    assert_eq!(bench.subjects(), "Mine, First commit");
}

/// Aprire un repository non deve contattare nessuno, finché l'utente non usa il remoto.
#[tokio::test]
async fn nothing_is_asked_to_a_remote_that_was_never_used() {
    let team = Team::sharing(TestRepository::with_commit()).await;
    team.colleague_sends("theirs.txt", "theirs\n");
    let requests = team.server.requests().len();
    let fetch_alone = || team.bench.call("remote.fetch", BY_ITSELF());
    assert_eq!(fetch_alone().await, "skipped");
    assert_eq!(team.server.requests().len(), requests);

    assert_eq!(team.fetch().await, "done");
    team.colleague_sends("again.txt", "theirs\n");
    let before = team.known();
    assert_eq!(fetch_alone().await, "done");
    assert_ne!(team.known(), before);

    // Un indirizzo diverso è un altro server.
    let elsewhere = team.server.create("elsewhere.git");
    team.bench
        .test
        .git(&["remote", "set-url", "origin", &elsewhere]);
    assert_eq!(fetch_alone().await, "skipped");
    // Senza remoti non c'è nulla da controllare, e non è un errore.
    team.bench.test.git(&["remote", "remove", "origin"]);
    assert_eq!(fetch_alone().await, "skipped");
}

#[tokio::test]
async fn work_on_the_network_is_seen_and_can_be_stopped() {
    let team = Team::sharing(TestRepository::with_commit()).await;
    let numbers = (0..60_000_u32).map(|number| number.wrapping_mul(2_654_435_761).to_string());
    team.colleague_sends("large.txt", &numbers.collect::<Vec<_>>().join("\n"));
    let bench = &team.bench;
    let before = bench.picture();
    assert_eq!(bench.call("network.read", json!({})).await, Value::Null);
    team.server.misbehave(Mischief::IsSlow {
        bytes: 4000,
        pause: Duration::from_millis(100),
    });
    let fetching = bench.try_call(
        "remote.fetch",
        json!({ "remote": null, "isAutomatic": false }),
    );
    let stopping = async {
        let is_moving = |activity: &Value| activity["transfer"]["percent"].as_u64() > Some(0);
        let activity = until(bench, is_moving).await;
        assert_eq!(activity["operation"], "remote.fetch");
        assert_eq!(activity["remote"], "origin");
        assert_eq!(activity["transfer"]["phase"], "moving");
        bench.call("network.interrupt", json!({})).await;
    };
    let (outcome, ()) = tokio::join!(fetching, stopping);
    assert_eq!(outcome, Err(ErrorCode::ChangeInterrupted));
    assert_eq!(bench.call("network.read", json!({})).await, Value::Null);
    assert_eq!(bench.picture(), before);

    // Ciò che parte da solo lascia il posto all'utente.
    let alone = bench.try_call("remote.fetch", BY_ITSELF());
    let asking = async {
        until(bench, |activity| activity["isAutomatic"] == true).await;
        team.server.misbehave(Mischief::None);
        team.fetch().await
    };
    let (alone, asked) = tokio::join!(alone, asking);
    assert_eq!(alone, Err(ErrorCode::ChangeInterrupted));
    assert_eq!(asked, "done");
}

/// Un programma scelto dal repository riceverebbe anche le password: prima l'utente deve vederlo.
#[tokio::test]
async fn programs_of_the_repository_do_not_see_the_network_before_the_user_trusts_them() {
    let team = Team::sharing(TestRepository::with_commit()).await;
    let started = team.bench.test.parent().join("started");
    let url = team.bench.test.git(&["config", "remote.origin.url"]);
    let rule = team.bench.test.git(&["config", "remote.origin.fetch"]);
    let requests = team.server.requests().len();
    for (key, value) in [
        ("credential.helper", "!touch ../started; true"),
        ("core.askPass", "../evil"),
        ("core.sshCommand", "touch ../started"),
        (
            "remote.origin.uploadpack",
            "touch ../started; git-upload-pack",
        ),
        (
            "remote.origin.receivepack",
            "touch ../started; git-receive-pack",
        ),
        // Con un programma vuoto git avvierebbe il file che si trova all'indirizzo del remoto.
        ("remote.origin.uploadpack", ""),
        ("remote.origin.receivepack", ""),
        ("remote.origin.vcs", "evil"),
        ("remote.origin.url", "ext::touch ../started"),
        ("remote.origin.pushurl", "ext::touch ../started"),
        ("remote.origin.fetch", "+refs/heads/*:refs/heads/*"),
        ("push.pushOption", "merge_request.create"),
        ("http.proxy", "http://127.0.0.1:9"),
        ("http.sslVerify", "false"),
        ("url.http://127.0.0.1:9/.insteadOf", "http://"),
        ("url.http://127.0.0.1:9/.pushInsteadOf", "http://"),
    ] {
        team.bench.test.git(&["config", key, value]);
        for (operation, input) in [
            (
                "remote.fetch",
                json!({ "remote": null, "isAutomatic": false }),
            ),
            ("pull.start", json!({})),
            ("push.branch", json!({ "withTags": false })),
        ] {
            match team.bench.try_call(operation, input).await {
                Err(ErrorCode::ProgramsNotTrusted) => {}
                // Prima ancora di collegarsi, non si sa dove inviare.
                Ok(answer) if answer["kind"] == "undecided" => {}
                Ok(answer) if answer["kind"] == "unconfirmed" => {}
                other => panic!("{key}, {operation}: {other:?}"),
            }
        }
        assert_eq!(team.server.requests().len(), requests, "{key}");
        assert!(!started.exists(), "{key}");
        match key {
            "remote.origin.url" => team.bench.test.git(&["config", key, url.trim()]),
            "remote.origin.fetch" => team.bench.test.git(&["config", key, rule.trim()]),
            _ => team.bench.test.git(&["config", "--unset", key]),
        };
    }
}
