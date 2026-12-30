//! Qualcuno crea dei branch con nomi scelti apposta.

#![cfg(any(windows, target_os = "macos"))]

use serde_json::json;
use talea_core::ErrorCode;

use super::{Scene, names};
use crate::operations::tests::bench::Bench;

/// Con un branch innocuo decide come si scrive la cartella: `release/1.0` qui sta in `Release/`. Poi crea
/// `Release/1.0`. Chi ha aperto quello rivisto deve continuare a ricevere da lì.
#[tokio::test]
async fn the_name_that_is_followed_comes_from_the_remote() {
    let mut scene = Scene::new().await;
    scene.set("Release/notes", &scene.reviewed);
    scene.set("release/1.0", &scene.reviewed);
    scene.fetch().await;
    let shown = names([
        ("Release/notes", &scene.reviewed),
        ("release/1.0", &scene.reviewed),
    ]);
    assert_eq!(scene.shown().await, shown);
    scene.restart().await;
    assert_eq!(scene.shown().await, shown, "offline");
    scene.open("release/1.0").await;
    let followed = scene.git(&["config", "branch.release/1.0.merge"]);
    assert_eq!(followed, "refs/heads/release/1.0");

    scene.set("Release/1.0", &scene.strange);
    assert_eq!(scene.pull().await.unwrap(), "up_to_date");
    scene.set("release/1.0", &scene.newer);
    for expected in ["done", "up_to_date"] {
        assert_eq!(scene.pull().await.unwrap(), expected);
        assert_eq!(scene.tip(), scene.newer);
        scene.fetch().await;
        let shown = scene.shown().await;
        assert_eq!(shown.get("release/1.0"), Some(&scene.newer), "{shown:?}");
        assert_eq!(shown.get("Release/1.0"), None, "{shown:?}");
        assert_eq!(scene.left_out().await, ["Release/1.0: release/1.0"]);
        scene.restart().await;
    }
    assert_eq!(scene.bench().text("strange.txt"), None);
}

/// Finché è solo si vede, ma con il suo nome: non con quello della cartella del team.
#[tokio::test]
async fn a_branch_alone_is_shown_with_its_own_name() {
    let scene = Scene::new().await;
    scene.set("release/1.0", &scene.reviewed);
    scene.fetch().await;
    scene.set("Release/1.1", &scene.strange);
    scene.fetch().await;
    let shown = names([
        ("release/1.0", &scene.reviewed),
        ("Release/1.1", &scene.strange),
    ]);
    assert_eq!(scene.shown().await, shown);
    scene.open("Release/1.1").await;
    let followed = scene.git(&["config", "branch.Release/1.1.merge"]);
    assert_eq!(followed, "refs/heads/Release/1.1");
}

/// Nessuno sa quale sia quello buono: chi c'era prima può essere lo sconosciuto.
#[tokio::test]
async fn without_a_proof_nobody_is_downloaded() {
    for first in ["release-2.0", "Release-2.0"] {
        for is_restarted in [false, true] {
            let mut scene = Scene::new().await;
            let other = if first == "release-2.0" {
                "Release-2.0"
            } else {
                "release-2.0"
            };
            scene.set(first, &scene.strange);
            scene.fetch().await;
            assert_eq!(scene.shown().await, names([(first, &scene.strange)]));
            if is_restarted {
                scene.restart().await;
            }
            scene.set(other, &scene.reviewed);
            // Ciò che si vedeva resta, con un nome che non può sembrare quello di nessuno.
            let trace = format!("{first}-{}", &scene.strange[..7]);
            for _ in 0..2 {
                scene.fetch().await;
                let shown = names([(&trace, &scene.strange)]);
                assert_eq!(scene.shown().await, shown, "{first} came first");
                let expected = ["Release-2.0: release-2.0", "release-2.0: Release-2.0"];
                assert_eq!(scene.left_out().await, expected);
            }
            // Rinominandone uno si torna a vederli tutti e due.
            scene.remove(first);
            scene.set("another", &scene.strange);
            scene.fetch().await;
            let shown = names([
                ("another", &scene.strange),
                (other, &scene.reviewed),
                (&trace, &scene.strange),
            ]);
            assert_eq!(scene.shown().await, shown);
            assert_eq!(scene.left_out().await, Vec::<String>::new());
        }
    }
}

/// Il branch che si segue viene eliminato, e lo sconosciuto ne crea uno che qui è lo stesso file. Anche al secondo pull
/// non arriva nulla di suo.
#[tokio::test]
async fn nobody_takes_the_place_of_a_deleted_branch() {
    for is_fetched_first in [true, false] {
        let mut scene = Scene::new().await;
        scene.set("release/1.0", &scene.reviewed);
        scene.fetch().await;
        scene.open("release/1.0").await;
        scene.remove("release/1.0");
        scene.set("Release/1.0", &scene.strange);
        if is_fetched_first {
            scene.fetch().await;
        }
        for _ in 0..2 {
            let refused = scene.pull().await.unwrap_err();
            assert_eq!(refused, ErrorCode::RemoteBranchMissing);
            assert_eq!(scene.tip(), scene.reviewed);
            let shown = scene.shown().await;
            assert!(
                !shown.values().any(|commit| *commit == scene.strange),
                "{shown:?}"
            );
            assert_eq!(scene.left_out().await, ["Release/1.0: release/1.0"]);
            scene.restart().await;
        }
        // Chi smette di seguirlo può vedere l'altro, con il suo nome.
        let input = json!({ "name": "release/1.0", "followed": null });
        scene.bench().call("branch.follow", input).await;
        scene.fetch().await;
        assert_eq!(
            scene.shown().await,
            names([("Release/1.0", &scene.strange)])
        );
    }
}

/// Dal terminale si è seguito il nome che mostrava il disco, che nel remoto non c'era. Poi qualcuno lo ha creato.
#[tokio::test]
async fn a_name_copied_from_the_disk_is_not_trusted() {
    let scene = Scene::new().await;
    scene.set("Release/notes", &scene.reviewed);
    scene.set("release/1.0", &scene.reviewed);
    let bench = scene.bench();
    bench.terminal(&["fetch", "--quiet", "origin"]);
    scene.git(&[
        "switch",
        "--quiet",
        "--create",
        "mine",
        "refs/remotes/origin/release/1.0",
    ]);
    scene.git(&["config", "branch.mine.remote", "origin"]);
    scene.git(&["config", "branch.mine.merge", "refs/heads/Release/1.0"]);
    scene.set("Release/1.0", &scene.strange);
    for _ in 0..2 {
        let refused = scene.pull().await.unwrap_err();
        assert_eq!(refused, ErrorCode::BranchesConfused);
        assert_eq!(scene.tip(), scene.reviewed);
    }
}

/// Dopo `git gc` i nomi stanno in un elenco, scritti come li vedeva il disco: git cerca solo quelli.
#[tokio::test]
async fn a_packed_name_can_still_be_followed() {
    let scene = Scene::new().await;
    scene.set("Release/notes", &scene.reviewed);
    scene.set("release/1.0", &scene.reviewed);
    scene.fetch().await;
    scene.git(&["pack-refs", "--all", "--prune"]);
    scene.open("release/1.0").await;
    let followed = scene.git(&["config", "branch.release/1.0.merge"]);
    assert_eq!(followed, "refs/heads/release/1.0");
    scene.set("release/1.0", &scene.newer);
    assert_eq!(scene.pull().await.unwrap(), "done");
    assert_eq!(scene.tip(), scene.newer);
}

/// `Main/x` vorrebbe una cartella dove c'è `main`. Un clone deve riuscire lo stesso.
#[tokio::test]
async fn a_folder_does_not_stop_a_clone() {
    let scene = Scene::new().await;
    scene.set("Main/x", &scene.strange);
    scene.set("topic", &scene.reviewed);
    scene.set("Topic/x", &scene.strange);
    let bench = Bench::new(talea_testkit::TestRepository::with_commit()).await;
    let folder = bench.test.parent().join("cloned");
    let url = scene.team.server.url("team.git");
    let input = json!({ "address": url, "folder": folder });
    bench.call_general("repo.clone", input).await.unwrap();
    let format = "--format=%(refname:lstrip=3)";
    let inside = ["-C", folder.to_str().unwrap(), "for-each-ref", format];
    let known = bench.test.git(&[&inside[..], &["refs/remotes"]].concat());
    // Fra `topic` e la sua cartella nessuno sa scegliere: resta fuori quello che da solo ne nasconderebbe tanti.
    let known: Vec<_> = known.lines().filter(|name| *name != "HEAD").collect();
    assert_eq!(known, ["Topic/x", "main"]);
    // E in un repository che c'era già.
    scene.fetch().await;
    assert_eq!(scene.shown().await, names([("Topic/x", &scene.strange)]));
    assert_eq!(scene.left_out().await, ["Main/x: main", "topic: Topic/x"]);
}

/// Pubblicando un branch se ne sceglie il nome: anche se uno che gli somiglia c'era già, il proprio si sa qual è.
#[tokio::test]
async fn a_published_branch_is_ones_own() {
    let mut scene = Scene::new().await;
    scene.set("Fix-1", &scene.strange);
    scene.fetch().await;
    scene.git(&["switch", "--quiet", "--create", "fix-1", "--no-track"]);
    let input = json!({ "remote": "origin", "name": "fix-1" });
    let sent = scene.bench().call("push.publish", input).await;
    assert_eq!(sent["kind"], "done", "{sent}");
    let own = scene.tip();
    scene.restart().await;
    scene.fetch().await;
    assert_eq!(scene.shown().await, names([("fix-1", &own)]));
    assert_eq!(scene.left_out().await, ["Fix-1: fix-1"]);
    assert_eq!(scene.pull().await.unwrap(), "up_to_date");
}

/// Prima di eliminare un branch si dice quali commit si perderebbero: i suoi, e non quelli di chi ne ha preso il posto.
#[tokio::test]
async fn the_commits_that_would_be_lost_are_counted_from_the_right_one() {
    let scene = Scene::new().await;
    scene.set("topic", &scene.newer);
    scene.fetch().await;
    scene.git(&["pack-refs", "--all", "--prune"]);
    scene.set("Topic", &scene.git(&["rev-parse", "origin/main"]));
    scene.bench().terminal(&["fetch", "--quiet", "origin"]);
    let input = json!({ "remote": "origin", "name": "topic" });
    let read = scene.bench().call("push.read_deleted", input).await;
    assert_eq!(read["commit"], json!(scene.newer));
    assert_eq!(read["onlyThere"]["total"], 2);
}
