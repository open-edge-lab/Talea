//! Gli ultimi commit di un branch restano, comunque ci provi chi può creare dei branch. E ciò che ha scritto un altro
//! programma non passa per quello di un altro.

#![cfg(any(windows, target_os = "macos"))]

use std::collections::BTreeMap;

use serde_json::json;
use talea_testkit::TestRepository;

use super::{Scene, names};
use crate::operations::tests::bench::Bench;

/// `topic` nel remoto non c'è più, e portava a un commit che non ha nessun altro. Chi vuole farlo sparire può dargli
/// prima un altro branch, e spostarlo dopo.
#[tokio::test]
async fn nobody_can_make_the_last_commits_vanish() {
    for holder in ["x", "Topic"] {
        for is_by_an_editor in [true, false] {
            let scene = Scene::new().await;
            scene.set("topic", &scene.reviewed);
            scene.fetch().await;
            scene.remove("topic");
            // Viene dopo `reviewed`.
            scene.set(holder, &scene.newer);
            let first = scene.team.known();
            if holder != "Topic" {
                scene.set("Topic", &first);
            }
            for commit in [&scene.newer, &first] {
                scene.set(holder, commit);
                if is_by_an_editor {
                    scene.bench().terminal(&["fetch", "--quiet", "origin"]);
                }
                scene.fetch().await;
                let case = format!("{holder}, by an editor: {is_by_an_editor}");
                assert!(scene.kept().contains(&scene.reviewed), "{case}");
            }
        }
    }
}

/// Il suo posto lo ha già preso un altro programma, che scarica senza badare ai nomi: anche con il commit di `main`, o
/// quando nel remoto non c'è già più.
#[tokio::test]
async fn a_name_that_was_overwritten_is_not_lost() {
    for is_still_there in [true, false] {
        for is_at_main in [true, false] {
            let scene = Scene::new().await;
            scene.set("topic", &scene.newer);
            scene.fetch().await;
            scene.remove("topic");
            let (main, strange) = (scene.team.known(), scene.strange.clone());
            let other = if is_at_main { &main } else { &strange };
            scene.set("Topic", other);
            scene.bench().terminal(&["fetch", "--quiet", "origin"]);
            let expected = if is_still_there {
                names([("Topic", other)])
            } else {
                scene.remove("Topic");
                names([("topic", &scene.newer)])
            };
            for _ in 0..2 {
                scene.fetch().await;
                let case = format!("still there: {is_still_there}, at main: {is_at_main}");
                assert_eq!(scene.shown().await, expected, "{case}");
                assert!(scene.kept().contains(&scene.newer), "{case}");
            }
        }
    }
}

/// Il team usa due nomi che qui si confondono, e un editor scarica da sé. A ogni invio non resta nulla in più.
#[tokio::test]
async fn whatever_passes_by_does_not_pile_up() {
    let scene = Scene::new().await;
    scene.set("topic", &scene.reviewed);
    scene.fetch().await;
    for commit in [&scene.reviewed, &scene.newer, &scene.strange] {
        scene.set("Fix", &scene.reviewed);
        scene.set("fix", commit);
        scene.set("main.LOCK", commit);
        scene.bench().terminal(&["fetch", "--quiet", "origin"]);
        scene.fetch().await;
        assert_eq!(scene.shown().await, names([("topic", &scene.reviewed)]));
        // Quello che c'era la prima volta, e basta.
        assert_eq!(scene.kept(), scene.reviewed);
    }
}

/// La finestra e il servizio insieme: ciò che impara una lo sa anche l'altra.
#[tokio::test]
async fn two_taleas_know_the_same_names() {
    let scene = Scene::new().await;
    scene.set("release/2.0", &scene.reviewed);
    scene.fetch().await;
    let other = Bench::new(TestRepository::with_commit()).await;
    let folder = json!({ "path": scene.bench().test.work_tree() });
    let opened = other.call_general("repo.open", folder).await.unwrap();
    let id = &opened["id"];
    let seen_there = async || {
        let input = json!({ "repository": id });
        let known = other.call_general("refs.list", input).await.unwrap();
        let branches = known["remoteBranches"].as_array().unwrap().iter();
        let text = |value: &serde_json::Value| value.as_str().unwrap().to_owned();
        let named = branches.map(|branch| (text(&branch["name"]), text(&branch["commit"])));
        named
            .filter(|(name, _)| name != "main")
            .collect::<BTreeMap<_, _>>()
    };
    assert_eq!(
        seen_there().await,
        names([("release/2.0", &scene.reviewed)])
    );
    scene.remove("release/2.0");
    scene.set("Release/2.0", &scene.strange);
    scene.fetch().await;
    let expected = scene.shown().await;
    assert_eq!(expected.get("Release/2.0"), Some(&scene.strange));
    assert_eq!(seen_there().await, expected);
}

/// Un branch in una cartella scritta in un altro modo, nell'elenco di git, ha un altro nome: non per questo i suoi
/// commit si trovano anche altrove.
#[tokio::test]
async fn deleting_says_what_is_only_there() {
    let scene = Scene::new().await;
    scene.set("Release/0-notes", &scene.team.known());
    scene.fetch().await;
    scene.set("release/1.0", &scene.newer);
    scene.fetch().await;
    let place = json!({ "remote": "origin", "name": "release/1.0" });
    let deleting = scene.bench().call("push.read_deleted", place).await;
    assert_eq!(deleting["onlyThere"]["total"], 2, "{deleting}");
}
