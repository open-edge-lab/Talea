//! Branch che nel remoto non ci sono più.

#![cfg(any(windows, target_os = "macos"))]

use talea_core::ErrorCode;

use super::{Scene, names};

/// Finché nessuno ne vuole il posto resta com'era, e con il suo nome: non con quello che dà il disco alla sua cartella.
/// Chi lo apre segue quello.
#[tokio::test]
async fn a_deleted_branch_keeps_its_name() {
    let mut scene = Scene::new().await;
    scene.set("Release/notes", &scene.reviewed);
    scene.set("release/1.0", &scene.newer);
    scene.fetch().await;
    scene.remove("release/1.0");
    let shown = names([
        ("Release/notes", &scene.reviewed),
        ("release/1.0", &scene.newer),
    ]);
    for _ in 0..2 {
        scene.fetch().await;
        assert_eq!(scene.shown().await, shown);
        scene.restart().await;
    }
    scene.open("release/1.0").await;
    let followed = scene.git(&["config", "branch.release/1.0.merge"]);
    assert_eq!(followed, "refs/heads/release/1.0");
    scene.set("Release/1.0", &scene.strange);
    let refused = scene.pull().await.unwrap_err();
    assert_eq!(refused, ErrorCode::RemoteBranchMissing);
    assert_eq!(scene.tip(), scene.newer);
}

/// Il branch che si segue è andato avanti con il terminale, e poi il team lo ha eliminato. Nel remoto ne nasce uno che
/// per il disco è lo stesso, ma qui non lo ha ancora scaricato nessuno: ciò che si vede non cambia.
#[tokio::test]
async fn a_twin_that_nobody_downloaded_changes_nothing() {
    let mut scene = Scene::new().await;
    scene.set("topic", &scene.reviewed);
    scene.fetch().await;
    scene.open("topic").await;
    scene.set("topic", &scene.newer);
    scene.bench().terminal(&["pull", "--quiet"]);
    assert_eq!(scene.tip(), scene.newer);
    scene.remove("topic");
    scene.set("Topic", &scene.strange);
    for _ in 0..2 {
        scene.restart().await;
        scene.fetch().await;
        assert_eq!(scene.shown().await, names([("topic", &scene.newer)]));
    }
}
