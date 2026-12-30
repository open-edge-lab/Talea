//! Un remoto cambia nome, o se ne va e poi torna: i suoi branch si chiamano ancora come nel remoto.

#![cfg(any(windows, target_os = "macos"))]

use serde_json::json;

use super::{Scene, names};

/// I nomi qui, senza rete, e ciò che si legge accanto al remoto.
#[tokio::test]
async fn names_follow_their_remote() {
    let mut scene = Scene::new().await;
    scene.set("Release/note", &scene.reviewed);
    scene.fetch().await;
    scene.set("release/1.0", &scene.newer);
    scene.set("Fix", &scene.reviewed);
    scene.set("fix", &scene.strange);
    scene.fetch().await;
    let expected = names([
        ("Release/note", &scene.reviewed),
        ("release/1.0", &scene.newer),
    ]);
    let left_out = ["Fix: fix", "fix: Fix"];
    let renaming = json!({ "name": "origin", "newName": "team" });
    let removing = json!({ "name": "origin" });
    for (operation, input, is_there) in [
        ("remote.rename", renaming, true),
        ("remote.remove", removing, false),
    ] {
        scene.bench().call(operation, input).await;
        let (shown, told) = (scene.shown().await, scene.left_out().await);
        if is_there {
            assert_eq!(
                (shown, &told[..]),
                (expected.clone(), &left_out.map(str::to_owned)[..])
            );
        } else {
            assert_eq!((shown.len(), told.len()), (0, 0));
        }
        scene.bench().call("undo.last", json!({})).await;
        assert_eq!(scene.shown().await, expected, "{operation}");
        assert_eq!(scene.left_out().await, left_out, "{operation}");
    }
    scene.restart().await;
    assert_eq!(scene.shown().await, expected);
    assert_eq!(scene.left_out().await, left_out);
}
