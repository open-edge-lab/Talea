//! Un tag del remoto che qui si confonde con uno dell'utente.

#![cfg(any(windows, target_os = "macos"))]

use std::path::PathBuf;

use serde_json::json;

use super::{Scene, names};

impl Scene {
    pub(super) fn tags(&self) -> String {
        self.git(&[
            "for-each-ref",
            "--format=%(refname:short) %(*objectname)%(objectname)",
            "refs/tags",
        ])
    }

    async fn clone_it(&self) -> PathBuf {
        let folder = self.bench().test.parent().join("cloned");
        let url = self.team.server.url("team.git");
        let input = json!({ "address": url, "folder": folder });
        let bench = self.bench();
        bench.call_general("repo.clone", input).await.unwrap();
        folder
    }
}

/// `v1.0` non è ancora in nessun remoto: se `V1.0` ne prendesse il posto non lo ritroverebbe più nessuno, e inviandolo
/// si pubblicherebbe il commit di un altro.
#[tokio::test]
async fn a_tag_not_sent_yet_stays() {
    for is_packed in [false, true] {
        for has_message in [false, true] {
            let mut scene = Scene::new().await;
            let mut arguments = vec!["tag", "--no-sign", "v1.0"];
            if has_message {
                arguments.extend(["--message", "First"]);
            }
            scene.git(&arguments);
            let own = scene.git(&["rev-parse", "refs/tags/v1.0"]);
            if is_packed {
                scene.git(&["pack-refs", "--all", "--prune"]);
            }
            let before = scene.tags();
            scene.set("topic", &scene.strange);
            scene.set_tag("V1.0", &scene.strange);
            let case = format!("packed: {is_packed}, message: {has_message}");
            for _ in 0..2 {
                scene.fetch().await;
                assert_eq!(scene.tags(), before, "{case}");
                assert_eq!(scene.git(&["rev-parse", "refs/tags/v1.0"]), own, "{case}");
                assert_eq!(scene.left_out().await, ["tag V1.0: v1.0"], "{case}");
                scene.restart().await;
            }
            let input = json!({ "remote": "origin", "name": "v1.0" });
            let sent = scene.bench().call("push.tag", input).await;
            assert_eq!(sent["kind"], "done", "{case}");
            let there = ["ls-remote", "origin", "refs/tags/v1.0"];
            let there = scene.git(&there);
            assert!(there.starts_with(&own), "{case}: {there}");
        }
    }
}

/// Un tag con un nome strano non deve fermare gli altri, né i branch: nemmeno in un clone.
#[tokio::test]
async fn a_strange_name_does_not_stop_the_others() {
    let mut scene = Scene::new().await;
    scene.set("main", &scene.reviewed);
    scene.set("topic", &scene.newer);
    scene.set_raw(&[b"refs/tags/x".as_slice(), &[0x90]].concat(), &scene.newer);
    let mut left_out = vec!["tag x\u{fffd}: not allowed"];
    if cfg!(windows) {
        scene.set_tag("aux", &scene.newer);
        left_out.insert(0, "tag aux: not allowed");
    }
    // Non è lo spazio con cui git divide i nomi.
    scene.set_tag("v2\u{a0}x", &scene.newer);
    scene.set_tag("v3.0", &scene.newer);
    let expected = ["v2\u{a0}x", "v3.0"];
    for commit in [&scene.newer, &scene.reviewed, &scene.newer] {
        scene.set("topic", commit);
        scene.fetch().await;
        assert_eq!(scene.shown().await["topic"], *commit);
        let names = scene.git(&["tag", "--list"]);
        assert_eq!(names.lines().collect::<Vec<_>>(), expected);
        assert_eq!(scene.left_out().await, left_out);
    }
    scene.restart().await;
    let folder = scene.clone_it().await;
    let inside = |arguments: &[&str]| {
        let folder = ["-C", folder.to_str().unwrap()];
        scene.git(&[&folder, arguments].concat())
    };
    let names = inside(&["tag", "--list"]);
    assert_eq!(names.lines().collect::<Vec<_>>(), expected);
    let topic = inside(&["rev-parse", "refs/remotes/origin/topic", "HEAD"]);
    assert_eq!(topic, format!("{}\n{}", scene.newer, scene.reviewed));
}

/// Con i commit arrivano i loro tag, anche quelli con un messaggio. Uno che non porta a nessun branch arriva solo in un
/// clone.
#[tokio::test]
async fn tags_follow_their_commits() {
    let scene = Scene::new().await;
    let colleague = &scene.team.colleague;
    colleague.git(&["tag", "--annotate", "--message", "Four", "v4", &scene.newer]);
    colleague.git(&["push", "--quiet", "origin", "v4"]);
    scene.set_tag("far", &scene.strange);
    scene.fetch().await;
    assert_eq!(scene.git(&["tag", "--list"]), "");
    scene.set("main", &scene.newer);
    // Così Talea sceglie i tag da sé, e non lascia fare a git.
    scene.set_tag("w", &scene.newer);
    scene.set_tag("W", &scene.newer);
    scene.fetch().await;
    assert_eq!(scene.git(&["tag", "--list"]), "v4");
    let kind = scene.git(&["cat-file", "-t", "refs/tags/v4"]);
    assert_eq!(kind, "tag");
    let folder = scene.clone_it().await;
    let inside = ["-C", folder.to_str().unwrap(), "tag", "--list"];
    assert_eq!(scene.git(&inside), "far\nv4");
}

/// L'utente vuole sempre tutti i tag, e uno nel remoto è stato spostato: il suo resta, e il resto arriva.
#[tokio::test]
async fn a_moved_tag_does_not_stop_the_others() {
    let scene = Scene::new().await;
    scene.set("release/1.90", &scene.reviewed);
    scene.set_tag("mine", &scene.reviewed);
    scene.git(&["config", "remote.origin.tagOpt", "--tags"]);
    scene.bench().trust().await;
    scene.fetch().await;
    scene.set_tag("mine", &scene.strange);
    let strange = [b"refs/heads/release/1.".as_slice(), &[0x90]].concat();
    scene.set_raw(&strange, &scene.strange);
    scene.set("topic", &scene.newer);
    for _ in 0..2 {
        scene.fetch().await;
        assert_eq!(scene.tags(), format!("mine {}", scene.reviewed));
        let shown = names([("release/1.90", &scene.reviewed), ("topic", &scene.newer)]);
        assert_eq!(scene.shown().await, shown);
    }
}

/// Fra due che arrivano insieme non si sa quale sia quello buono.
#[tokio::test]
async fn two_new_tags_with_the_same_letters_do_not_arrive() {
    let scene = Scene::new().await;
    scene.set("topic", &scene.newer);
    scene.set_tag("v2.0", &scene.reviewed);
    scene.set_tag("V2.0", &scene.newer);
    scene.set_tag("v3.0", &scene.newer);
    for _ in 0..2 {
        scene.fetch().await;
        assert_eq!(scene.tags(), format!("v3.0 {}", scene.newer));
        assert_eq!(scene.left_out().await, ["tag V2.0: v2.0", "tag v2.0: V2.0"]);
    }
}
