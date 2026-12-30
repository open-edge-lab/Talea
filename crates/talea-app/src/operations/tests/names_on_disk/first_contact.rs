//! La prima volta che Talea si collega: il repository c'era già, e nel remoto c'è già anche lo sconosciuto.

#![cfg(any(windows, target_os = "macos"))]

use super::{Scene, names};

/// Il nome di un branch senza cartelle non può venire da come lo scrive il disco: chi ci lavora deve poter ricevere.
#[tokio::test]
async fn a_branch_in_use_is_received_beside_a_namesake() {
    let scene = Scene::new().await;
    scene.set("develop", &scene.reviewed);
    scene.set("Develop", &scene.strange);
    scene.git(&["switch", "--quiet", "--create", "develop"]);
    scene.git(&["config", "branch.develop.remote", "origin"]);
    scene.git(&["config", "branch.develop.merge", "refs/heads/develop"]);
    for expected in ["done", "up_to_date"] {
        assert_eq!(scene.pull().await.unwrap(), expected);
        assert_eq!(scene.tip(), scene.reviewed);
        scene.fetch().await;
        assert_eq!(scene.shown().await, names([("develop", &scene.reviewed)]));
        assert_eq!(scene.left_out().await, ["Develop: develop"]);
    }
}

/// Chi prepara un repository ci può scrivere anche i nomi che Talea ricorda.
#[tokio::test]
async fn names_written_by_others_do_not_stop_anything() {
    for is_pull_first in [true, false] {
        let mut scene = Scene::new().await;
        scene.set("main", &scene.reviewed);
        let strange = "origin own main\norigin not-allowed main\norigin same-file main Main\n\
            origin own MAIN/x\norigin tag-same-file v1 V1\n";
        let place = scene.bench().test.work_tree().join(".git");
        std::fs::write(place.join("talea-remote-names"), strange).unwrap();
        scene.restart().await;
        if is_pull_first {
            assert_eq!(scene.pull().await.unwrap(), "done");
            assert_eq!(scene.tip(), scene.reviewed);
        }
        scene.fetch().await;
        assert_eq!(scene.team.known(), scene.reviewed);
        assert_eq!(scene.left_out().await, Vec::<String>::new());
    }
}
