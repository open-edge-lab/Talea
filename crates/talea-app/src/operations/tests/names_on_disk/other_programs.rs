//! Fra i branch di un remoto scrivono anche altri programmi: un editor che scarica da sé, senza badare ai nomi, e
//! l'utente dal terminale.

#![cfg(any(windows, target_os = "macos"))]

use super::{Scene, names};

/// Il team ha eliminato `release/2.0`. Quello dello sconosciuto nasce e sparisce fra due controlli di Talea, ma nel
/// frattempo lo scarica un altro programma.
#[tokio::test]
async fn what_somebody_else_downloaded_is_not_the_deleted_branch() {
    for is_restarted in [false, true] {
        let mut scene = Scene::new().await;
        scene.set("release/2.0", &scene.reviewed);
        scene.fetch().await;
        scene.remove("release/2.0");
        scene.set("Release/2.0", &scene.strange);
        scene.bench().terminal(&["fetch", "--quiet", "origin"]);
        scene.remove("Release/2.0");
        if is_restarted {
            scene.restart().await;
        }
        scene.fetch().await;
        let trace = format!("release-2.0-{}", &scene.strange[..7]);
        assert_eq!(
            scene.shown().await,
            names([(&trace, &scene.strange)]),
            "restarted: {is_restarted}"
        );
    }
}

/// Uno sconosciuto crea un branch e lo elimina subito, ma intanto lo ha scaricato un editor. La cartella `release` è
/// del team, e sul disco il suo si chiamerebbe come quelli del team.
#[tokio::test]
async fn a_branch_that_talea_never_saw_does_not_look_like_one_of_the_team() {
    let mut scene = Scene::new().await;
    scene.set("release/2.0", &scene.reviewed);
    scene.fetch().await;
    scene.set("Release/3.0", &scene.strange);
    scene.bench().terminal(&["fetch", "--quiet", "origin"]);
    scene.remove("Release/3.0");
    let trace = format!("release-3.0-{}", &scene.strange[..7]);
    let expected = names([(&trace, &scene.strange), ("release/2.0", &scene.reviewed)]);
    for _ in 0..2 {
        scene.fetch().await;
        assert_eq!(scene.shown().await, expected);
        scene.restart().await;
    }
}

/// Un branch inviato dal terminale, e subito eliminato nel remoto dopo averlo unito, resta com'è.
#[tokio::test]
async fn what_the_user_sent_is_still_his() {
    let scene = Scene::new().await;
    let bench = scene.bench();
    bench.test.git(&["switch", "--quiet", "--create", "mine"]);
    for name in ["one.txt", "two.txt"] {
        bench.test.write(name, "mine\n");
        bench.test.commit(name);
        bench.terminal(&["push", "--quiet", "--set-upstream", "origin", "mine"]);
        if name == "one.txt" {
            scene.fetch().await;
        }
    }
    scene.remove("mine");
    let mine = scene.tip();
    for _ in 0..2 {
        scene.fetch().await;
        assert_eq!(scene.shown().await, names([("mine", &mine)]));
    }
}

/// Chi tiene fra i branch del remoto le richieste che prova le ritrova dove le ha messe.
#[tokio::test]
async fn what_the_user_asked_for_by_name_stays() {
    let scene = Scene::new().await;
    scene.fetch().await;
    scene.set_raw(b"refs/pull/12/head", &scene.newer);
    let rule = "refs/pull/12/head:refs/remotes/origin/pr/12";
    scene
        .bench()
        .terminal(&["fetch", "--quiet", "origin", rule]);
    for _ in 0..2 {
        scene.fetch().await;
        assert_eq!(scene.shown().await, names([("pr/12", &scene.newer)]));
    }
}

/// Mentre Talea scarica, l'utente pubblica un branch dal terminale. Nel suo elenco non c'era ancora.
#[tokio::test]
async fn a_branch_that_appears_meanwhile_stays() {
    let scene = Scene::new().await;
    scene.set("topic", &scene.reviewed);
    scene.fetch().await;
    scene.set("topic", &scene.newer);
    let bench = scene.bench();
    let (folder, variables) = (bench.test.work_tree().to_owned(), bench.test.variables());
    scene.team.server.meanwhile(move || {
        let mut git = std::process::Command::new("git");
        git.args(["update-ref", "refs/remotes/origin/Later/mine", "HEAD"]);
        let done = git.current_dir(folder).envs(variables).status().unwrap();
        assert!(done.success());
    });
    scene.fetch().await;
    let mine = scene.tip();
    let expected = names([("Later/mine", &mine), ("topic", &scene.newer)]);
    assert_eq!(scene.shown().await, expected);
}
