//! Un collega riscrive un branch che qui sta in una cartella scritta in un altro modo. Quali commit ha tolto lo dice la
//! storia di dove si trovava, e git la elimina insieme al nome.

#![cfg(any(windows, target_os = "macos"))]

use serde_json::json;

use super::Scene;

/// Un branch innocuo fa nascere la cartella `Release`. L'utente lavora su `release/1.0`, e ne ha tutti i commit.
async fn working_on_a_release(is_packed: bool) -> Scene {
    let scene = Scene::new().await;
    scene.set("Release/note", &scene.reviewed);
    scene.fetch().await;
    scene.set("release/1.0", &scene.newer);
    scene.fetch().await;
    scene.open("release/1.0").await;
    assert_eq!(scene.tip(), scene.newer);
    if is_packed {
        // Come fa `git gc`: i nomi passano in un elenco, e le cartelle vuote se ne vanno.
        scene.git(&["pack-refs", "--all"]);
    }
    scene
}

async fn assert_that_the_pull_asks(scene: &Scene, case: &str) {
    let outcome = scene.bench().call("pull.start", json!({})).await;
    assert_eq!(outcome["kind"], "rewritten", "{case}");
    let withdrawn = outcome["withdrawn"].as_array().unwrap();
    assert_eq!(withdrawn.len(), 1, "{case}");
    assert_eq!(withdrawn[0]["subject"], "newer.txt", "{case}");
}

/// Se ne accorge prima il controllo automatico. Poi il branch si sposta ancora: non basta ricordare dov'era alla fine.
#[tokio::test]
async fn a_pull_after_a_fetch_still_knows_what_was_withdrawn() {
    for is_packed in [false, true] {
        let scene = working_on_a_release(is_packed).await;
        for target in [&scene.strange, &scene.reviewed] {
            scene.set("release/1.0", target);
            scene.fetch().await;
        }
        let case = format!("packed: {is_packed}");
        assert_that_the_pull_asks(&scene, &case).await;
        scene.bench().call("pull.rebase", json!({})).await;
        assert_eq!(scene.tip(), scene.reviewed, "{case}");
    }
}

/// Il resto arriva subito dopo il pull, mentre l'utente legge la domanda.
#[tokio::test]
async fn a_fetch_does_not_forget_what_the_pull_has_found() {
    for is_packed in [false, true] {
        let scene = working_on_a_release(is_packed).await;
        scene.set("release/1.0", &scene.strange);
        let case = format!("packed: {is_packed}");
        assert_that_the_pull_asks(&scene, &case).await;
        scene.fetch().await;
        assert_that_the_pull_asks(&scene, &case).await;
        scene.fetch().await;
        scene.bench().call("pull.rebase", json!({})).await;
        assert_eq!(scene.tip(), scene.strange, "{case}");
    }
}
