//! L'ultimo nome che porta a dei commit non sparisce mai, comunque ci provi chi può creare dei branch. E ciò che ha
//! scritto un altro programma non passa per quello di un altro.

#![cfg(any(windows, target_os = "macos"))]

use std::collections::BTreeMap;

use serde_json::json;
use talea_testkit::TestRepository;

use super::{Scene, names};
use crate::operations::tests::bench::Bench;

impl Scene {
    /// Vero se da qualche branch del remoto si raggiunge ancora.
    async fn still_reaches(&self, commit: &str) -> bool {
        let shown = self.shown().await;
        shown.values().any(|other| {
            let base = self.git(&["merge-base", commit, other]);
            base == *commit
        })
    }
}

/// `topic` nel remoto non c'è più, e portava a un commit che non ha nessun altro. Poi arriva chi vuole farlo sparire.
#[tokio::test]
async fn nobody_can_make_the_last_trace_vanish() {
    let long = "y".repeat(240);
    let tricks: [(&str, &[&str]); 4] = [
        // Un branch che qui non si può nemmeno indicare, con lo stesso commit.
        ("refs/heads/-x", &[]),
        // Due che si confondono, e un altro al posto di `topic`.
        ("refs/heads/x", &["Topic", "X"]),
        // Uno con un nome che qui sarebbe troppo lungo.
        (&long, &["Topic"]),
        // Una cartella dove dovrebbe stare la traccia.
        ("trace/x", &["Topic"]),
    ];
    for (number, (holder, others)) in tricks.into_iter().enumerate() {
        let scene = Scene::new().await;
        scene.set("topic", &scene.newer);
        scene.fetch().await;
        assert!(scene.still_reaches(&scene.newer).await);
        scene.remove("topic");
        let holder = match holder {
            "trace/x" => format!("refs/heads/topic-{}/x", &scene.newer[..7]),
            name if name.starts_with("refs/") => name.to_owned(),
            name => format!("refs/heads/{name}"),
        };
        let commit = if number == 3 {
            &scene.reviewed
        } else {
            &scene.newer
        };
        scene.set_raw(holder.as_bytes(), commit);
        scene.fetch().await;
        for name in others {
            let commit = if *name == "X" {
                &scene.newer
            } else {
                &scene.strange
            };
            scene.set(name, commit);
        }
        scene.fetch().await;
        assert!(scene.still_reaches(&scene.newer).await, "trick {number}");
        // Poi se ne va, e con lui l'unico altro posto in cui si trovava.
        let server = &scene.team.server;
        server.set_packed("team.git", holder.as_bytes(), None);
        for name in others {
            scene.remove(name);
        }
        for _ in 0..2 {
            scene.fetch().await;
            assert!(scene.still_reaches(&scene.newer).await, "trick {number}");
        }
    }
}

/// Nemmeno in due mosse: prima un branch che porta agli stessi commit, poi lo si sposta.
#[tokio::test]
async fn whoever_moves_later_does_not_count() {
    for is_the_same_name in [true, false] {
        let scene = Scene::new().await;
        scene.set("topic", &scene.reviewed);
        scene.fetch().await;
        scene.remove("topic");
        let holder = if is_the_same_name { "Topic" } else { "x" };
        // Viene dopo `reviewed`.
        scene.set(holder, &scene.newer);
        if !is_the_same_name {
            scene.set("Topic", &scene.team.known());
        }
        scene.fetch().await;
        let first = scene.team.known();
        for name in [holder, "Topic"] {
            scene.set(name, &first);
        }
        for _ in 0..2 {
            scene.fetch().await;
            let case = format!("the same name: {is_the_same_name}");
            assert!(scene.still_reaches(&scene.reviewed).await, "{case}");
        }
    }
}

/// Nemmeno se il suo posto lo ha già preso un altro programma, che scarica senza badare ai nomi.
#[tokio::test]
async fn a_name_that_was_overwritten_leaves_a_trace() {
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
            if !is_still_there {
                scene.remove("Topic");
            }
            let trace = format!("topic-{}", &scene.newer[..7]);
            let mut expected = names([(&trace, &scene.newer)]);
            if is_still_there {
                expected.insert("Topic".to_owned(), other.clone());
            } else if !is_at_main {
                expected.insert(format!("Topic-{}", &strange[..7]), strange.clone());
            }
            for _ in 0..2 {
                scene.fetch().await;
                let case = format!("still there: {is_still_there}, at main: {is_at_main}");
                assert_eq!(scene.shown().await, expected, "{case}");
            }
        }
    }
}

/// Il team usa due nomi che qui si confondono, e un editor scarica da sé. A ogni invio non resta una traccia in più.
#[tokio::test]
async fn traces_do_not_pile_up() {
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
    }
}

/// Nemmeno dandole proprio il nome della traccia.
#[tokio::test]
async fn a_trace_is_not_a_branch_with_its_name() {
    for is_at_once in [true, false] {
        let scene = Scene::new().await;
        scene.set("topic", &scene.newer);
        scene.fetch().await;
        scene.set("Topic", &scene.strange);
        scene.remove("topic");
        scene.fetch().await;
        let trace = format!("topic-{}", &scene.newer[..7]);
        let expected = names([("Topic", &scene.strange), (&trace, &scene.newer)]);
        assert_eq!(scene.shown().await, expected);
        if !is_at_once {
            scene.fetch().await;
        }
        scene.set(&trace, &scene.strange);
        for _ in 0..2 {
            scene.fetch().await;
            let shown = scene.shown().await;
            assert_eq!(shown.get(&trace), Some(&scene.strange));
            assert!(scene.still_reaches(&scene.newer).await);
        }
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
