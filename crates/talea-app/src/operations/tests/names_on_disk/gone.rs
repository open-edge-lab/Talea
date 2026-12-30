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

/// Il team elimina `topic`, e lo sconosciuto crea `Topic`. Crea anche il branch che sembrerebbe la traccia di quello di
/// prima.
#[tokio::test]
async fn the_last_trace_is_not_taken_by_a_stranger() {
    let scene = Scene::new().await;
    scene.set("topic", &scene.newer);
    scene.fetch().await;
    scene.remove("topic");
    let trace = format!("topic-{}", &scene.newer[..7]);
    let other = trace.to_uppercase();
    scene.set("Topic", &scene.strange);
    scene.set(&other, &scene.strange);
    for _ in 0..2 {
        scene.fetch().await;
        let expected = names([
            ("Topic", &scene.strange),
            (&other, &scene.strange),
            (&format!("{trace}-2"), &scene.newer),
        ]);
        assert_eq!(scene.shown().await, expected);
    }
}
