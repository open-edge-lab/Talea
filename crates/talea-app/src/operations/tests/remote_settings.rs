//! Remoti aggiunti, rinominati, spostati e tolti, e ritorno indietro.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::Bench;

/// Un repository con un remoto, `origin`, in cui ci sono già `main` e `topic`. È una cartella accanto, e l'utente ha
/// già visto che inviando partirebbero i suoi hook.
async fn with_team() -> Bench {
    let test = TestRepository::with_commit();
    test.git(&["branch", "topic"]);
    test.git(&["clone", "--quiet", "--bare", ".", "../team.git"]);
    test.git(&["remote", "add", "origin", "../team.git"]);
    test.git(&["fetch", "--quiet", "origin"]);
    test.git(&["remote", "set-head", "origin", "main"]);
    test.git(&["branch", "--quiet", "--set-upstream-to=origin/main", "main"]);
    let bench = Bench::new(test).await;
    bench.trust().await;
    bench
}

/// Riferimenti e configurazione, che le altre prove non guardano.
fn settings(bench: &Bench) -> (Vec<String>, Vec<String>) {
    let known = bench.test.git(&["config", "--local", "--list"]);
    let mut known: Vec<_> = known.lines().map(str::to_owned).collect();
    known.sort();
    (bench.picture(), known)
}

/// La stessa richiesta, su `origin`.
fn origin(mut input: Value) -> Value {
    input["name"] = json!("origin");
    input
}

async fn names(bench: &Bench) -> Vec<String> {
    let known = bench.call("remote.list", json!({})).await;
    let remotes = known["remotes"].as_array().unwrap().iter();
    let line = |remote: &Value| format!("{} {}", remote["name"], remote["url"]);
    remotes
        .map(|remote| line(remote).replace('"', ""))
        .collect()
}

#[tokio::test]
async fn every_change_can_be_undone() {
    let bench = with_team().await;
    let before = settings(&bench);
    let changes = [
        (
            "remote.add",
            json!({ "name": "team/fork", "address": " ../fork.git " }),
        ),
        ("remote.rename", origin(json!({ "newName": "upstream" }))),
        (
            "remote.change_url",
            origin(json!({ "address": "https://example.com/a.git" })),
        ),
        ("remote.remove", origin(json!({}))),
        ("branch.follow", json!({ "name": "main", "followed": null })),
        (
            "branch.follow",
            json!({ "name": "topic", "followed": { "kind": "remote", "remote": "origin", "name": "topic" } }),
        ),
    ];
    let expected = [
        vec!["origin ../team.git", "team/fork ../fork.git"],
        vec!["upstream ../team.git"],
        vec!["origin https://example.com/a.git"],
        vec![],
        vec!["origin ../team.git"],
        vec!["origin ../team.git"],
    ];
    for ((operation, input), expected) in changes.into_iter().zip(expected) {
        bench.call(operation, input).await;
        assert_eq!(names(&bench).await, expected, "{operation}");
        assert_ne!(settings(&bench), before, "{operation}");
        bench.call("undo.last", json!({})).await;
        assert_eq!(settings(&bench), before, "{operation}");
    }
}

/// Aggiungere un remoto e scaricarne i branch sono due momenti: tornando indietro spariscono anche quelli.
#[tokio::test]
async fn undoing_an_addition_takes_its_branches_away() {
    let bench = with_team().await;
    let before = settings(&bench);
    let input = json!({ "name": "copy", "address": "../team.git" });
    bench.call("remote.add", input).await;
    bench.terminal(&["fetch", "--quiet", "copy"]);
    assert_ne!(bench.test.git(&["for-each-ref", "refs/remotes/copy"]), "");
    bench.call("undo.last", json!({})).await;
    assert_eq!(settings(&bench), before);
}

/// Con più di un indirizzo si riceve dal primo e si invia a tutti: cambia solo il primo, e la sua password non compare
/// fra gli argomenti di git.
#[tokio::test]
async fn only_the_first_of_two_addresses_changes() {
    let bench = with_team().await;
    let first = "https://me:s[e]c.ret@example.com/a.git";
    let second = "https://example.org/a.git";
    bench.test.git(&["config", "remote.origin.url", first]);
    bench
        .test
        .git(&["config", "--add", "remote.origin.url", second]);
    let before = settings(&bench);
    let input = origin(json!({ "address": "https://example.com/b.git" }));
    bench.call("remote.change_url", input).await;
    let urls = bench
        .test
        .git(&["config", "--get-all", "remote.origin.url"]);
    let urls: Vec<_> = urls.lines().collect();
    assert_eq!(urls, ["https://example.com/b.git", second]);
    let log = bench.call("commands.read", json!({ "after": 0 })).await;
    assert!(!log.to_string().contains("s[e]c"), "{log}");
    bench.call("undo.last", json!({})).await;
    assert_eq!(settings(&bench), before);
}

/// Ciò che qualcun altro cambia nel frattempo non si perde.
#[tokio::test]
async fn an_address_changed_again_stays() {
    let bench = with_team().await;
    let input = origin(json!({ "address": "https://example.com/a.git" }));
    bench.call("remote.change_url", input).await;
    bench.terminal(&["remote", "set-url", "origin", "https://example.com/b.git"]);
    let refused = bench.refused("undo.last", json!({ "step": 1 })).await;
    assert_eq!(refused, ErrorCode::UndoNotPossible);
    assert_eq!(names(&bench).await, ["origin https://example.com/b.git"]);
}

#[tokio::test]
async fn names_that_would_be_confused_are_refused() {
    let bench = with_team().await;
    for name in ["origin", "Origin", "origin/fork"] {
        let input = json!({ "name": name, "address": "../fork.git" });
        let refused = bench.refused("remote.add", input).await;
        assert_eq!(refused, ErrorCode::NameTaken, "{name}");
    }
    let gone = json!({ "name": "gone", "newName": "other" });
    let refused = bench.refused("remote.rename", gone).await;
    assert_eq!(refused, ErrorCode::RemoteUnknown);
    let nowhere = json!({ "kind": "remote", "remote": "origin", "name": "gone" });
    let input = json!({ "name": "main", "followed": nowhere });
    let refused = bench.refused("branch.follow", input).await;
    assert_eq!(refused, ErrorCode::FilesChanged);
}

/// Un indirizzo può essere un comando per git: non deve nemmeno finire nella configurazione.
#[tokio::test]
async fn an_address_that_is_a_command_is_refused() {
    let bench = with_team().await;
    let before = settings(&bench);
    for address in ["ext::sh -c touch% marker", "--upload-pack=x", "", "a\nb"] {
        for (operation, name) in [("remote.add", "bad"), ("remote.change_url", "origin")] {
            let input = json!({ "name": name, "address": address });
            let refused = bench.refused(operation, input).await;
            assert_eq!(refused, ErrorCode::OperationInputInvalid, "{address}");
        }
    }
    assert_eq!(settings(&bench), before);
}

/// Una password scritta nell'indirizzo dal terminale resta nella configurazione, e basta.
#[tokio::test]
async fn a_password_in_an_address_is_never_shown() {
    let bench = with_team().await;
    let address = "https://me:secret-word@example.com/a.git";
    bench.terminal(&["remote", "set-url", "origin", address]);
    let input = origin(json!({ "newName": "other" }));
    bench.call("remote.rename", input).await;
    let stored = bench.test.git(&["config", "remote.other.url"]);
    assert_eq!(stored, address);
    let log = bench.call("commands.read", json!({ "after": 0 })).await;
    let shown = bench.call("remote.list", json!({})).await;
    let next = bench.call("undo.next", json!({})).await;
    for text in [log, shown, next].map(|value| value.to_string()) {
        assert!(!text.contains("secret-word"), "{text}");
    }
}

/// Il nome di un remoto può contenere una `/`: i suoi branch sono di quel remoto, e ci si lavora come con gli altri.
#[tokio::test]
async fn a_remote_with_a_folder_in_its_name_is_like_the_others() {
    let bench = with_team().await;
    bench.test.git(&["branch", "--quiet", "-D", "topic"]);
    let renaming = origin(json!({ "newName": "team/fork" }));
    bench.call("remote.rename", renaming).await;
    let known = bench.call("refs.list", json!({})).await;
    let branches = known["remoteBranches"].as_array().unwrap().iter();
    let branches: Vec<_> = branches
        .map(|branch| {
            (
                branch["remote"].as_str().unwrap(),
                branch["name"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(branches, [("team/fork", "main"), ("team/fork", "topic")]);
    let input = json!({ "remote": "team/fork", "name": "topic", "localChanges": "keep" });
    assert_eq!(bench.call("branch.track", input).await["kind"], "done");
    let pulled = bench.call("pull.merge", json!({})).await;
    assert_eq!(pulled["kind"], "up_to_date");
}

/// Le versioni vecchie di git accettano `team/fork` accanto a `team`, e i branch dei due stanno nella stessa cartella:
/// chi può scrivere nel primo ci può mettere un `fork/main`. Non ci si collega finché uno dei due non cambia nome.
#[tokio::test]
async fn remotes_that_share_a_folder_are_not_used() {
    let bench = with_team().await;
    let renaming = origin(json!({ "newName": "team" }));
    bench.call("remote.rename", renaming).await;
    for (key, value) in [
        ("remote.team/fork.url", "../team.git"),
        (
            "remote.team/fork.fetch",
            "+refs/heads/*:refs/remotes/team/fork/*",
        ),
    ] {
        bench.test.git(&["config", key, value]);
    }
    bench.trust().await;
    let before = settings(&bench);
    for remote in ["team", "team/fork"] {
        let input = json!({ "remote": remote, "isAutomatic": false });
        let refused = bench.try_call("remote.fetch", input).await;
        assert_eq!(refused, Err(ErrorCode::RemotesOverlap), "{remote}");
    }
    let refused = bench.try_call("pull.merge", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::RemotesOverlap));
    assert_eq!(settings(&bench), before);
    let renaming = json!({ "name": "team/fork", "newName": "fork" });
    bench.call("remote.rename", renaming).await;
    for remote in ["team", "fork"] {
        let input = json!({ "remote": remote, "isAutomatic": false });
        bench.call("remote.fetch", input).await;
    }
    let known = bench.call("refs.list", json!({})).await;
    let branches = known["remoteBranches"].as_array().unwrap().iter();
    let forked = branches.filter(|branch| branch["remote"] == "fork").count();
    assert_eq!(forked, 2);
}
