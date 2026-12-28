//! Inviare dove l'utente non si aspetta. Un repository ricevuto da altri può mandare il suo lavoro anche a loro, con
//! delle impostazioni che nessuno guarda.

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::{Team, commit, head, origin, sent, team};

/// Cambia la configurazione del repository, dato l'indirizzo di un altro posto.
type Change = fn(&Team, &str);

fn to_two_places(team: &Team, elsewhere: &str) {
    let add = ["config", "--add", "remote.origin.url", elsewhere];
    team.bench.test.git(&add);
}

fn only_elsewhere(team: &Team, elsewhere: &str) {
    let set = ["config", "remote.origin.pushurl", elsewhere];
    team.bench.test.git(&set);
}

/// Il branch segue `origin`, ma la configurazione lo invia a un altro remoto, dove sembra che ci sia già stato.
fn to_another_remote(team: &Team, elsewhere: &str) {
    let test = &team.bench.test;
    test.git(&["remote", "add", "other", elsewhere]);
    test.git(&["update-ref", "refs/remotes/other/main", "HEAD~1"]);
    test.git(&["config", "branch.main.pushRemote", "other"]);
}

async fn confirm(team: &Team, remote: &Value) -> Result<Value, ErrorCode> {
    let seen = json!({ "name": remote["name"], "sendsTo": remote["sendsTo"] });
    team.bench.try_call("remote.confirm", seen).await
}

#[tokio::test]
async fn unexpected_addresses_are_shown_before_sending() {
    let changes: [(Change, &str, usize); 3] = [
        (to_two_places, "origin", 2),
        (only_elsewhere, "origin", 1),
        (to_another_remote, "other", 1),
    ];
    for (change, name, addresses) in changes {
        let team = team().await;
        let elsewhere = team.server.create("elsewhere.git");
        commit(&team.bench.test, "secret.txt");
        change(&team, &elsewhere);
        let known = team.in_remote("refs/heads/main");
        let requests = team.server.requests().len();
        let asked = team.push().await;
        assert_eq!(asked["kind"], "unconfirmed", "{asked}");
        let remote = &asked["remote"];
        assert_eq!(remote["name"], name);
        let sends_to = remote["sendsTo"].as_array().unwrap();
        assert_eq!(sends_to.len(), addresses);
        assert!(sends_to.contains(&json!(elsewhere)));
        assert_eq!(team.server.requests().len(), requests);

        // Conta ciò che l'utente ha visto.
        let mut other = remote.clone();
        other["sendsTo"] = json!(["https://example.com/a.git"]);
        let refused = confirm(&team, &other).await;
        assert_eq!(refused, Err(ErrorCode::FilesChanged));
        assert_eq!(team.push().await["kind"], "unconfirmed");
        confirm(&team, remote).await.unwrap();
        let outcome = team.push().await;
        assert_eq!(outcome["kind"], "done", "{outcome}");
        let arrived = ["for-each-ref", "--format=%(objectname)", "refs/heads/main"];
        let arrived = team.server.git("elsewhere.git", &arrived);
        assert_eq!(arrived.trim(), head(&team.bench));
        if addresses == 1 {
            assert_eq!(team.in_remote("refs/heads/main"), known);
        }
    }
}

/// Lo stesso vale per tutto ciò che cambia un remoto, non solo per i commit.
#[tokio::test]
async fn nothing_reaches_an_unexpected_address() {
    let team = team().await;
    let bench = &team.bench;
    bench.test.git(&["tag", "v1"]);
    let elsewhere = team.server.create("elsewhere.git");
    to_two_places(&team, &elsewhere);
    let commit = head(bench);
    let requests = team.server.requests().len();
    for (operation, input) in [
        ("push.publish", origin("topic")),
        (
            "push.overwrite",
            json!({ "branch": "main", "remote": "origin", "name": "main", "seen": commit }),
        ),
        ("push.tag", json!({ "remote": null, "name": "v1" })),
        ("push.tag", json!({ "remote": "origin", "name": "v1" })),
        ("push.delete_tag", json!({ "remote": null, "name": "v1" })),
        (
            "push.delete_branch",
            json!({ "remote": "origin", "name": "main", "seen": commit }),
        ),
    ] {
        let asked = bench.call(operation, input).await;
        assert_eq!(asked["kind"], "unconfirmed", "{operation}: {asked}");
    }
    assert_eq!(team.server.requests().len(), requests);
}

/// La configurazione può far seguire al branch un remoto che si chiama quasi come quello vero: riceverne qualcosa non
/// vuol dire sapere dove si invia.
#[tokio::test]
async fn a_remote_among_others_is_shown_before_sending() {
    let team = team().await;
    let test = &team.bench.test;
    let elsewhere = team.server.create("elsewhere.git");
    test.git(&["push", "--quiet", &elsewhere, "main"]);
    test.git(&["remote", "add", "orig\u{456}n", &elsewhere]);
    test.git(&["fetch", "--quiet", "orig\u{456}n"]);
    test.git(&["branch", "--quiet", "--set-upstream-to=orig\u{456}n/main"]);
    team.fetch().await;
    commit(test, "secret.txt");
    let asked = team.push().await;
    assert_eq!(asked["kind"], "unconfirmed", "{asked}");
    assert_eq!(asked["remote"]["sendsTo"], json!([elsewhere]));
    confirm(&team, &asked["remote"]).await.unwrap();
    assert_eq!(team.push().await["kind"], "done");
    commit(test, "again.txt");
    assert_eq!(team.push().await["kind"], "done");
}

/// Anche scegliendo dove pubblicare si vedono solo dei nomi, e quello proposto lo dice la configurazione. Averne
/// eliminato un branch, o aver provato senza riuscirci, non vuol dire averne visto l'indirizzo.
#[tokio::test]
async fn a_place_to_publish_is_shown_before_sending() {
    let team = team().await;
    let bench = &team.bench;
    let elsewhere = team.server.create("elsewhere.git");
    let test = &bench.test;
    test.git(&["push", "--quiet", &elsewhere, "main", "main:old"]);
    test.git(&["remote", "add", "other", &elsewhere]);
    test.git(&["fetch", "--quiet", "other"]);
    test.git(&["config", "remote.pushDefault", "other"]);
    test.git(&["switch", "--quiet", "--create", "topic"]);
    commit(test, "secret.txt");
    let place = |name: &str| json!({ "remote": "other", "name": name });
    let asked = bench.call("push.publish", place("topic")).await;
    assert_eq!(asked["kind"], "unconfirmed", "{asked}");
    assert_eq!(asked["remote"]["sendsTo"], json!([elsewhere]));

    let mut old = place("old");
    old["seen"] = json!(test.git(&["rev-parse", "main"]));
    let deleted = bench.call("push.delete_branch", old).await;
    assert_eq!(deleted["kind"], "done", "{deleted}");
    let asked = bench.call("push.publish", place("topic")).await;
    assert_eq!(asked["kind"], "unconfirmed", "{asked}");
    confirm(&team, &asked["remote"]).await.unwrap();
    let sent = bench.call("push.publish", place("topic")).await;
    assert_eq!(sent["kind"], "done", "{sent}");
}

/// Senza le password i due indirizzi si mostrano uguali: che siano diversi lo dicono quelli veri.
#[tokio::test]
async fn addresses_that_look_the_same_are_shown_before_sending() {
    let team = team().await;
    let test = &team.bench.test;
    let url = test.git(&["config", "remote.origin.url"]);
    let with = |account: &str| url.replace("://", &format!("://{account}@"));
    test.git(&["config", "remote.origin.url", &with("me:one")]);
    test.git(&["config", "remote.origin.pushurl", &with("me:two")]);
    commit(test, "secret.txt");
    let asked = team.push().await;
    assert_eq!(asked["kind"], "unconfirmed", "{asked}");
    let remote = &asked["remote"];
    assert_eq!(remote["sendsTo"], json!([remote["url"]]));
}

/// Git li decodifica, e toglie le parentesi quadre: porterebbero tutti a `evil.example`. Prima di usarli l'utente li
/// legge per intero.
#[tokio::test]
async fn an_address_that_deceives_is_shown_as_it_is() {
    for address in [
        "git://evil.example:%39%34%31%38/@github.com/team/app.git",
        "ssh://evil.example:22%2F@github.com/team/app.git",
        "ssh://a:b@[evil.example]@github.com/team/app.git",
        "ssh://git@github.com/team@[evil.example]/app.git",
    ] {
        let team = team().await;
        let bench = &team.bench;
        only_elsewhere(&team, address);
        commit(&bench.test, "secret.txt");
        let asked = team.push().await;
        assert_eq!(asked["kind"], "unconfirmed", "{asked}");
        assert_eq!(asked["remote"]["sendsTo"], json!([address]));
        confirm(&team, &asked["remote"]).await.unwrap();
        let push = bench.try_call("push.branch", json!({ "withTags": false }));
        assert_eq!(push.await, Err(ErrorCode::ProgramsNotTrusted));
        let known = bench.call("repo.programs", json!({ "paths": [] })).await;
        assert!(known.to_string().contains(address), "{known}");
    }
}

/// Dove si riceve si invia, senza chiedere nulla.
#[tokio::test]
async fn the_usual_place_needs_no_question() {
    let team = team().await;
    commit(&team.bench.test, "one.txt");
    assert_eq!(team.push().await, sent("main", Some(1), 0));
}
