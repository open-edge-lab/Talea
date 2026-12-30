//! Fra i branch di un remoto scrivono anche altri programmi: un editor che scarica da sé, senza badare ai nomi, e
//! l'utente dal terminale.

#![cfg(any(windows, target_os = "macos"))]

use super::{Scene, names};

/// Il team ha eliminato `release-2.0`. Quello dello sconosciuto nasce e sparisce fra due controlli di Talea, ma nel
/// frattempo lo scarica un altro programma: il file porta il suo nome. Torna quello del team, dov'era, anche per git.
#[tokio::test]
async fn what_somebody_else_downloaded_is_not_the_deleted_branch() {
    for is_packed in [false, true] {
        for is_restarted in [false, true] {
            let mut scene = Scene::new().await;
            scene.set("release-2.0", &scene.reviewed);
            scene.fetch().await;
            if is_packed {
                // Come dopo un clone: quando il branch va avanti, nell'elenco resta dov'era.
                scene.git(&["pack-refs", "--all"]);
            }
            scene.set("release-2.0", &scene.newer);
            scene.fetch().await;
            scene.remove("release-2.0");
            scene.set("Release-2.0", &scene.strange);
            scene.bench().terminal(&["fetch", "--quiet", "origin"]);
            scene.remove("Release-2.0");
            for _ in 0..2 {
                if is_restarted {
                    scene.restart().await;
                }
                scene.fetch().await;
                let case = format!("packed: {is_packed}, restarted: {is_restarted}");
                let shown = names([("release-2.0", &scene.newer)]);
                assert_eq!(scene.shown().await, shown, "{case}");
                let place = "refs/remotes/origin/release-2.0";
                assert_eq!(scene.git(&["rev-parse", place]), scene.newer, "{case}");
            }
        }
    }
}

/// Una giornata qualunque, con Talea chiusa: dei branch vanno avanti, uno nasce, e poi il team li unisce e li elimina.
/// Li ha scaricati solo il terminale, o un editor: resta ciò che c'è, come per git.
#[tokio::test]
async fn a_deleted_branch_stays_where_it_got_to() {
    let mut scene = Scene::new().await;
    for name in ["me/feature", "topic"] {
        scene.set(name, &scene.reviewed);
    }
    scene.fetch().await;
    for name in ["me/feature", "topic", "quick/fix", "hotfix"] {
        scene.set(name, &scene.newer);
    }
    scene.bench().terminal(&["fetch", "--quiet", "origin"]);
    for name in ["me/feature", "topic", "quick/fix", "hotfix"] {
        scene.remove(name);
    }
    // Uno sconosciuto ne mette uno, con un nome che non è testo, proprio lì.
    scene.set_raw(
        &[b"refs/heads/x".as_slice(), &[0x90]].concat(),
        &scene.newer,
    );
    let shown = names([
        ("hotfix", &scene.newer),
        ("me/feature", &scene.newer),
        ("quick/fix", &scene.newer),
        ("topic", &scene.newer),
    ]);
    for _ in 0..2 {
        scene.restart().await;
        scene.fetch().await;
        assert_eq!(scene.shown().await, shown);
    }
}

/// L'ultimo invio non lo aveva ancora visto Talea quando lo ha coperto un altro branch: resta anche quello. Dopo un
/// clone la storia del nome comincia solo allora.
#[tokio::test]
async fn whatever_was_there_before_the_twin_is_kept() {
    for is_still_there in [true, false] {
        for is_cloned in [true, false] {
            let scene = Scene::new().await;
            scene.set("topic", &scene.reviewed);
            scene.fetch().await;
            let bench = scene.bench();
            if is_cloned {
                let logs = bench.test.work_tree().join(".git/logs/refs/remotes/origin");
                std::fs::remove_file(logs.join("topic")).unwrap();
            }
            scene.set("topic", &scene.newer);
            bench.terminal(&["fetch", "--quiet", "origin"]);
            scene.remove("topic");
            scene.set("Topic", &scene.strange);
            bench.terminal(&["fetch", "--quiet", "origin"]);
            if !is_still_there {
                scene.remove("Topic");
            }
            scene.fetch().await;
            let kept = scene.kept();
            for commit in [&scene.reviewed, &scene.newer] {
                let case = format!("still there: {is_still_there}, cloned: {is_cloned}");
                assert!(kept.contains(commit), "{case}");
            }
        }
    }
}

/// `fix` lo ha portato il terminale, e Talea lo mostra. Poi nasce `Fix`, e non si vede più nessuno dei due: i suoi
/// commit restano.
#[tokio::test]
async fn a_new_branch_covered_by_a_twin_is_kept() {
    let scene = Scene::new().await;
    scene.fetch().await;
    scene.set("fix", &scene.reviewed);
    scene.bench().terminal(&["fetch", "--quiet", "origin"]);
    assert_eq!(scene.shown().await, names([("fix", &scene.reviewed)]));
    scene.set("Fix", &scene.strange);
    scene.fetch().await;
    assert_eq!(scene.shown().await, names([]));
    assert_eq!(scene.kept(), scene.reviewed);
}

/// Lo stesso, per un branch eliminato prima che Talea leggesse il primo elenco: qui è rimasto, come in ogni clone di
/// qualche tempo fa.
#[tokio::test]
async fn a_branch_that_was_already_gone_is_not_replaced() {
    let mut scene = Scene::new().await;
    scene.set("release-2.0", &scene.reviewed);
    scene.bench().terminal(&["fetch", "--quiet", "origin"]);
    scene.remove("release-2.0");
    scene.fetch().await;
    let shown = names([("release-2.0", &scene.reviewed)]);
    assert_eq!(scene.shown().await, shown);
    scene.set("Release-2.0", &scene.strange);
    scene.bench().terminal(&["fetch", "--quiet", "origin"]);
    scene.remove("Release-2.0");
    for _ in 0..2 {
        scene.restart().await;
        scene.fetch().await;
        assert_eq!(scene.shown().await, shown);
    }
}

/// Al primo scaricamento in un repository che c'era già: `fix` è qui da mesi, e `Fix` è appena nato. Nessuno dei due si
/// vede, ma i commit che c'erano restano.
#[tokio::test]
async fn whatever_was_here_before_talea_is_kept() {
    let scene = Scene::new().await;
    scene.set("fix", &scene.reviewed);
    scene.bench().terminal(&["fetch", "--quiet", "origin"]);
    scene.set("Fix", &scene.strange);
    scene.fetch().await;
    assert_eq!(scene.shown().await, names([]));
    assert_eq!(scene.kept(), scene.reviewed);
}

/// Fra i branch del remoto può tenere i suoi anche un altro programma, come `git svn`: li sposta quando vuole.
#[tokio::test]
async fn whatever_another_tool_keeps_there_is_left_alone() {
    let scene = Scene::new().await;
    let place = "refs/remotes/origin/trunk/last";
    for number in 1..3 {
        let test = &scene.bench().test;
        test.write("mine.txt", &format!("{number}\n"));
        test.commit("Mine");
        let (commit, why) = (scene.tip(), format!("r{number}"));
        scene.git(&["update-ref", "-m", &why, place, &commit]);
        for _ in 0..2 {
            scene.fetch().await;
            assert_eq!(scene.shown().await, names([("trunk/last", &commit)]));
        }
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

/// Chi tiene fra i branch del remoto le richieste che prova le ritrova dove le ha messe, una per una o tutte insieme.
#[tokio::test]
async fn what_the_user_asked_for_stays() {
    let scene = Scene::new().await;
    scene.fetch().await;
    for rule in [
        "+refs/pull/12/head:refs/remotes/origin/pr/12",
        "+refs/pull/*/head:refs/remotes/origin/pr/*",
    ] {
        for commit in [&scene.reviewed, &scene.newer] {
            scene.set_raw(b"refs/pull/12/head", commit);
            let bench = scene.bench();
            bench.terminal(&["fetch", "--quiet", "origin", rule]);
            for _ in 0..2 {
                scene.fetch().await;
                assert_eq!(scene.shown().await, names([("pr/12", commit)]));
            }
        }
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
