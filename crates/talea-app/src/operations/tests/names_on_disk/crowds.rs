//! Chi crea tanti branch, o ne crea con nomi che git non riesce a scrivere, non impedisce agli altri di arrivare.

#![cfg(any(windows, target_os = "macos"))]

use serde_json::json;
use talea_core::ErrorCode;

use super::{Scene, names};

/// Il primo nome che si scrive non è mai uno di questi: chi ne crea tanti non impedisce agli altri di arrivare.
#[tokio::test]
async fn a_crowd_of_names_does_not_stop_the_others() {
    let scene = Scene::new().await;
    scene.set("topic", &scene.reviewed);
    scene.fetch().await;
    let mut locks = Vec::new();
    for number in 0..40 {
        let name = format!("0-{number:02}");
        scene.set(&name, &scene.strange);
        locks.push(scene.lock(&format!("refs/remotes/origin/{name}")));
    }
    scene.set("main", &scene.newer);
    scene.set("topic", &scene.newer);
    // Quello principale arriva subito, gli altri al più qualche volta dopo.
    scene.fetch().await;
    assert_eq!(scene.team.known(), scene.newer);
    for _ in 0..5 {
        scene.fetch().await;
    }
    assert_eq!(scene.shown().await, names([("topic", &scene.newer)]));
    assert_eq!(scene.left_out().await.len(), 40);
    for lock in locks {
        std::fs::remove_file(lock).unwrap();
    }
    scene.fetch().await;
    assert_eq!(scene.shown().await.len(), 41);
    assert_eq!(scene.left_out().await, Vec::<String>::new());
}

/// Un nome che qui sarebbe troppo lungo non è un errore: gli altri arrivano, anche la prima volta.
#[cfg(windows)]
#[tokio::test]
async fn a_name_that_is_too_long_does_not_stop_the_others() {
    let scene = Scene::new().await;
    let endless = "x".repeat(240);
    scene.set("topic", &scene.reviewed);
    scene.set(&endless, &scene.strange);
    scene.set_tag(&endless, &scene.reviewed);
    scene.fetch().await;
    assert_eq!(scene.shown().await, names([("topic", &scene.reviewed)]));
    let told = [
        format!("{endless}: too long"),
        format!("tag {endless}: too long"),
    ];
    assert_eq!(scene.left_out().await, told);
    // Chi permette a git i percorsi lunghi lo riceve.
    scene.git(&["config", "core.longpaths", "true"]);
    scene.fetch().await;
    assert_eq!(scene.shown().await.get(&endless), Some(&scene.strange));
    assert_eq!(scene.left_out().await, Vec::<String>::new());
}

/// Git tiene la storia di ogni nome in un'altra cartella, più lunga: se non ci sta si ferma a metà, dopo aver scritto
/// gli altri. Nemmeno così se ne ferma uno.
#[cfg(windows)]
#[tokio::test]
async fn names_whose_history_does_not_fit_do_not_stop_the_others() {
    let scene = Scene::new().await;
    let place = scene
        .bench()
        .test
        .work_tree()
        .join(".git/refs/remotes/origin/");
    let used = place.to_string_lossy().encode_utf16().count();
    let folder = "x".repeat(245 - used);
    for number in 0..30 {
        scene.set(&format!("{folder}/{number}"), &scene.strange);
        scene.set(&format!("z-{number}"), &scene.reviewed);
    }
    scene.fetch().await;
    assert_eq!(scene.shown().await.len(), 30);
    let left_out = scene.left_out().await;
    assert_eq!(left_out.len(), 30);
    assert!(left_out.iter().all(|name| name.ends_with(": too long")));
}

/// Dove dovrebbe stare la storia di un nome c'è altro: git se ne accorge solo mentre scrive, a metà.
#[tokio::test]
async fn a_name_that_git_cannot_finish_does_not_stop_the_others() {
    let scene = Scene::new().await;
    let logs = scene
        .bench()
        .test
        .work_tree()
        .join(".git/logs/refs/remotes/origin");
    for number in 0..30 {
        scene.set(&format!("a-{number:02}"), &scene.reviewed);
        if number % 3 == 0 {
            let inside = logs.join(format!("a-{number:02}/inside"));
            std::fs::create_dir_all(&inside).unwrap();
            std::fs::write(inside.join("file"), "").unwrap();
        }
    }
    scene.fetch().await;
    assert_eq!(scene.shown().await.len(), 20);
    assert_eq!(scene.left_out().await.len(), 10);
    // I nuovi arrivano subito: quelli che non si possono scrivere vengono dopo.
    scene.set("b", &scene.newer);
    scene.fetch().await;
    assert_eq!(scene.shown().await.get("b"), Some(&scene.newer));
}

/// Un nome può contenere un apostrofo: git si lamenta di quello, e non dell'altro che comincia allo stesso modo.
#[tokio::test]
async fn the_right_name_is_blamed() {
    let scene = Scene::new().await;
    let lock = scene.lock("refs/remotes/origin/release'x");
    for commit in [&scene.reviewed, &scene.newer] {
        scene.set("release", commit);
        scene.set("release'x", commit);
        scene.set("topic", commit);
        scene.fetch().await;
        let expected = names([("release", commit), ("topic", commit)]);
        assert_eq!(scene.shown().await, expected);
        assert_eq!(scene.left_out().await, ["release'x: not written"]);
    }
    std::fs::remove_file(lock).unwrap();
}

/// `main.LOCK` è la prenotazione di `main`, e `main.LOCK.LOCK` quella di `main.LOCK`: vanno tolti uno per volta.
#[tokio::test]
async fn a_chain_of_locks_does_not_stop_anybody() {
    let scene = Scene::new().await;
    scene.set("topic", &scene.reviewed);
    scene.fetch().await;
    for commit in [&scene.reviewed, &scene.newer] {
        for name in [
            "main.LOCK",
            "main.LOCK.LOCK",
            "topic.LOCK/x",
            "topic.LOCK/x.LOCK",
        ] {
            scene.set(name, &scene.strange);
        }
        scene.bench().terminal(&["fetch", "--quiet", "origin"]);
        scene.set("main", commit);
        scene.set("topic", commit);
        scene.fetch().await;
        assert_eq!(scene.team.known(), *commit);
        assert_eq!(scene.shown().await, names([("topic", commit)]));
    }
}

/// Un editor ha appena scaricato `main.LOCK`, e per un momento si vede: come branch locale fermerebbe `main`.
#[tokio::test]
async fn a_name_that_blocks_others_is_not_opened() {
    let scene = Scene::new().await;
    scene.set("main.LOCK", &scene.reviewed);
    let bench = scene.bench();
    bench.terminal(&["fetch", "--quiet", "origin"]);
    let folder = dunce::canonicalize(bench.test.parent())
        .unwrap()
        .join("other");
    let branch = json!({ "kind": "remote", "remote": "origin", "name": "main.LOCK" });
    let track = json!({ "remote": "origin", "name": "main.LOCK", "localChanges": "keep" });
    for (operation, input) in [
        (
            "worktree.add",
            json!({ "folder": folder, "branch": branch }),
        ),
        ("branch.track", track),
    ] {
        let refused = bench.try_call(operation, input).await;
        assert_eq!(refused, Err(ErrorCode::NameNotAllowed), "{operation}");
    }
    bench.test.write("mine.txt", "mine\n");
    bench.test.commit("Mine");
}
