//! Qualcuno chiede un branch o un tag per nome, e qui se ne vede solo un altro che per il disco è lo stesso.

#![cfg(any(windows, target_os = "macos"))]

use serde_json::json;
use talea_core::ErrorCode;

use super::{Scene, names};

/// Succede con una finestra aperta prima dell'ultimo scaricamento, o a chi scrive il nome a mano.
#[tokio::test]
async fn nobody_answers_for_another_branch() {
    let scene = Scene::new().await;
    scene.set("Release/1.0", &scene.strange);
    scene.fetch().await;
    assert_eq!(
        scene.shown().await,
        names([("Release/1.0", &scene.strange)])
    );
    let before = scene.tip();
    let asked = json!({ "kind": "remote", "remote": "origin", "name": "release/1.0" });
    let place = json!({ "remote": "origin", "name": "release/1.0" });
    let gone = ErrorCode::FilesChanged;
    let cases = [
        (
            "merge.start",
            json!({ "branch": asked, "localChanges": "put_aside" }),
            gone,
        ),
        (
            "branch.track",
            json!({ "remote": "origin", "name": "release/1.0", "localChanges": "put_aside" }),
            gone,
        ),
        (
            "branch.follow",
            json!({ "name": "main", "followed": asked }),
            gone,
        ),
        ("push.read_deleted", place, ErrorCode::RemoteBranchMissing),
    ];
    for (operation, input, expected) in cases {
        let refused = scene.bench().try_call(operation, input).await;
        assert_eq!(refused.unwrap_err(), expected, "{operation}");
        assert_eq!(scene.tip(), before, "{operation}");
    }
    let local = scene.git(&["for-each-ref", "--format=%(refname)", "refs/heads"]);
    assert_eq!(local, "refs/heads/main");
    scene.open("Release/1.0").await;
    assert_eq!(scene.tip(), scene.strange);
}

/// Se no si pubblicherebbe il tag di uno sconosciuto con il nome che usa il team.
#[tokio::test]
async fn nobody_answers_for_another_tag() {
    let scene = Scene::new().await;
    scene.set("topic", &scene.strange);
    scene.set_tag("Releases/v9", &scene.strange);
    scene.fetch().await;
    assert_eq!(scene.tags(), format!("Releases/v9 {}", scene.strange));
    let input = json!({ "remote": "origin", "name": "releases/v9" });
    let refused = scene.bench().try_call("push.tag", input).await;
    assert_eq!(refused.unwrap_err(), ErrorCode::FilesChanged);
    let there = scene.git(&["ls-remote", "--tags", "origin"]);
    assert_eq!(there.lines().count(), 1, "{there}");
}
