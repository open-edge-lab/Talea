//! Un posto che non si riesce a liberare, o che qualcuno occupa apposta. Chi lo doveva prendere aspetta, e ciò che c'è
//! non deve sembrare suo.

#![cfg(any(windows, target_os = "macos"))]

use serde_json::json;
use talea_core::ErrorCode;

use super::{Scene, names};

impl Scene {
    /// Fa finta che git si sia fermato mentre cambiava questo nome: da lì in poi nessuno lo può cambiare.
    fn lock(&self, name: &str) -> std::path::PathBuf {
        let git_dir = self.bench().test.work_tree().join(".git");
        let lock = git_dir.join(format!("{name}.lock"));
        std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
        std::fs::write(&lock, "").unwrap();
        lock
    }

    async fn refuses_to_merge(&self, name: &str) {
        let branch = json!({ "kind": "remote", "remote": "origin", "name": name });
        let input = json!({ "branch": branch, "localChanges": "put_aside" });
        let refused = self.bench().try_call("merge.start", input).await;
        assert_eq!(refused, Err(ErrorCode::FilesChanged), "{name}");
    }
}

/// Il team dà a un branch nuovo il nome che uno sconosciuto aveva già usato, scritto in un altro modo. Il commit dello
/// sconosciuto si trova ancora lì.
#[tokio::test]
async fn a_newcomer_never_gets_the_commit_of_the_one_before() {
    // Tiene occupato il file del branch, oppure l'elenco in cui git lo ha messo.
    for packed in [false, true] {
        for is_restarted in [false, true] {
            let mut scene = Scene::new().await;
            scene.set("Release/2.0", &scene.strange);
            scene.fetch().await;
            let lock = if packed {
                scene.git(&["pack-refs", "--all"]);
                scene.lock("packed-refs")
            } else {
                scene.lock("refs/remotes/origin/Release/2.0")
            };
            scene.remove("Release/2.0");
            scene.set("release/2.0", &scene.reviewed);
            scene.set("topic", &scene.newer);
            let trace = format!("Release-2.0-{}", &scene.strange[..7]);
            for _ in 0..2 {
                scene.fetch().await;
                // Quello di prima si vede ancora, con il suo nome.
                let expected = names([("Release/2.0", &scene.strange), ("topic", &scene.newer)]);
                let mut shown = scene.shown().await;
                if packed {
                    // Finché l'elenco è occupato non si toglie nemmeno il nome che era servito a non perderlo.
                    shown.remove(&trace);
                }
                assert_eq!(shown, expected, "packed: {packed}");
                assert_eq!(scene.left_out().await, ["release/2.0: not written"]);
                scene.refuses_to_merge("release/2.0").await;
                if is_restarted {
                    scene.restart().await;
                }
            }
            // Appena si libera torna tutto a posto, e di ciò che c'era resta la traccia.
            std::fs::remove_file(lock).unwrap();
            scene.fetch().await;
            let expected = names([
                (&trace, &scene.strange),
                ("release/2.0", &scene.reviewed),
                ("topic", &scene.newer),
            ]);
            assert_eq!(scene.shown().await, expected, "packed: {packed}");
            assert_eq!(scene.left_out().await, Vec::<String>::new());
        }
    }
}

/// Se ci ha scritto un altro programma non si sa nemmeno di chi sia: finché non si riesce a toglierlo non si vede,
/// anche se poi nel remoto spariscono tutti.
#[tokio::test]
async fn whatever_has_no_name_is_not_shown() {
    let mut scene = Scene::new().await;
    scene.set("Release/2.0", &scene.reviewed);
    scene.fetch().await;
    scene.set("Release/2.0", &scene.strange);
    scene.bench().terminal(&["fetch", "--quiet", "origin"]);
    let lock = scene.lock("refs/remotes/origin/Release/2.0");
    scene.remove("Release/2.0");
    scene.set("release/2.0", &scene.reviewed);
    scene.fetch().await;
    assert_eq!(scene.shown().await, names([]));
    assert_eq!(scene.left_out().await, ["release/2.0: not written"]);
    scene.remove("release/2.0");
    for _ in 0..2 {
        scene.fetch().await;
        assert_eq!(scene.shown().await, names([]));
        scene.restart().await;
    }
    std::fs::remove_file(lock).unwrap();
    scene.fetch().await;
    let trace = format!("Release-2.0-{}", &scene.strange[..7]);
    assert_eq!(scene.shown().await, names([(&trace, &scene.strange)]));
}

/// `main.LOCK` per il disco è il file con cui git prenota `main`. Git non ammette quel nome, ma scritto così sì.
#[tokio::test]
async fn nobody_can_block_a_branch_with_a_name() {
    for is_from_terminal in [false, true] {
        let scene = Scene::new().await;
        let blocking = ["main.LOCK", "topic.Lock/x", "HEAD.LOCK"];
        scene.set("topic", &scene.reviewed);
        scene.fetch().await;
        for name in blocking {
            scene.set(name, &scene.strange);
        }
        scene.set_tag("v2.0.LOCK", &scene.reviewed);
        if is_from_terminal {
            // Git non se ne accorge, e li scrive.
            scene.bench().terminal(&["fetch", "--quiet", "origin"]);
        }
        scene.set("main", &scene.newer);
        scene.set("topic", &scene.newer);
        scene.set_tag("v2.0", &scene.newer);
        scene.fetch().await;
        let case = format!("from the terminal: {is_from_terminal}");
        assert_eq!(scene.team.known(), scene.newer, "{case}");
        let mut shown = scene.shown().await;
        assert_eq!(shown.remove("topic"), Some(scene.newer.clone()), "{case}");
        // Ciò che aveva scritto il terminale resta con un nome che non dà fastidio.
        for (name, commit) in shown {
            assert!(is_from_terminal && name.ends_with(&commit[..7]), "{name}");
        }
        let left_out = scene.left_out().await;
        let expected = ["HEAD.LOCK", "main.LOCK", "topic.Lock/x"];
        let expected = expected.map(|name| format!("{name}: not allowed"));
        assert_eq!(left_out[..3], expected, "{case}");
        if !is_from_terminal {
            assert_eq!(left_out[3..], ["tag v2.0.LOCK: not allowed"]);
            assert!(scene.tags().contains(&format!("v2.0 {}", scene.newer)));
        }
        scene.git(&["remote", "set-head", "origin", "main"]);
    }
}

/// Con un remoto aggiunto a mano, `origin` vorrebbe dire il branch di chi lo ha chiamato `head`.
#[tokio::test]
async fn nobody_takes_the_name_of_the_remote() {
    let scene = Scene::new().await;
    scene.git(&["update-ref", "--no-deref", "-d", "refs/remotes/origin/HEAD"]);
    scene.set("head", &scene.strange);
    scene.set("Head/x", &scene.strange);
    scene.fetch().await;
    assert_eq!(scene.shown().await, names([]));
    let found = std::process::Command::new("git")
        .args([
            "rev-parse",
            "--verify",
            "--quiet",
            "refs/remotes/origin/HEAD",
        ])
        .current_dir(scene.bench().test.work_tree())
        .envs(scene.bench().test.variables())
        .status();
    assert!(!found.unwrap().success());
    let expected = ["Head/x: not allowed", "head: not allowed"];
    assert_eq!(scene.left_out().await, expected);
}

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

/// Pubblicando un branch git prova a scriverlo anche qui. Se non ci riesce, lì c'è ancora l'altro.
#[tokio::test]
async fn a_branch_just_published_is_not_the_one_before() {
    for is_locked in [false, true] {
        let scene = Scene::new().await;
        scene.set("Fix-1", &scene.strange);
        scene.fetch().await;
        let bench = scene.bench();
        bench.test.git(&["switch", "--quiet", "--create", "fix-1"]);
        bench.test.write("mine.txt", "mine\n");
        bench.test.commit("Mine");
        let lock = is_locked.then(|| scene.lock("refs/remotes/origin/Fix-1"));
        let place = json!({ "remote": "origin", "name": "fix-1" });
        let sent = bench.call("push.publish", place).await;
        assert_eq!(sent["kind"], "done");
        let shown = scene.shown().await;
        let expected = if is_locked {
            names([("Fix-1", &scene.strange)])
        } else {
            names([("fix-1", &scene.tip())])
        };
        assert_eq!(shown, expected, "locked: {is_locked}");
        if let Some(lock) = lock {
            std::fs::remove_file(lock).unwrap();
        }
        // Lo segue un branch locale: fra i due vale quello.
        scene.fetch().await;
        let mine = scene.tip();
        assert_eq!(scene.shown().await.get("fix-1"), Some(&mine));
        assert_eq!(scene.left_out().await, ["Fix-1: fix-1"]);
    }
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
