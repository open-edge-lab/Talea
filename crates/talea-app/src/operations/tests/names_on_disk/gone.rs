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
