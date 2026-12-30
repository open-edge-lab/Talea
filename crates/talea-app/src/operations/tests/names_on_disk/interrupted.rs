//! Lo scaricamento si ferma a metà, o qualcuno cambia il remoto mentre Talea ci lavora.

use serde_json::json;
use talea_git::faults::{Fault, Faults, Step};

use super::{Scene, names};

/// In qualunque momento Talea si chiuda, nessuno prende il posto di un altro, e un tag non ancora inviato resta.
#[tokio::test]
async fn whenever_talea_closes_nothing_is_confused() {
    let mut scene = Scene::new().await;
    let mut number = 0;
    for step in [Step::Reading, Step::Changing, Step::Writing] {
        for after in 0.. {
            number += 1;
            let (own, theirs) = (format!("release/{number}"), format!("Release/{number}"));
            let (tag, other_tag) = (format!("v{number}.0"), format!("V{number}.0"));
            scene.set(&own, &scene.reviewed);
            scene.fetch().await;
            scene.git(&["tag", "--no-sign", &tag, "origin/main"]);
            scene.set(&theirs, &scene.strange);
            scene.set("topic", &scene.strange);
            scene.set_tag(&other_tag, &scene.strange);

            let faults = Faults::at(step, after, Fault::Close);
            let input = json!({ "remote": null, "isAutomatic": false });
            let fetching = scene.bench().try_call("remote.fetch", input);
            let _ = faults.during(fetching).await;
            let is_over = !faults.has_happened();
            let case = format!("{step:?} {after}");
            // Ciò che trova chiunque, anche dal terminale.
            let format = "--format=%(objectname) %(refname:lstrip=3)";
            let known = scene.git(&["for-each-ref", format, "refs/remotes/origin/"]);
            let known = known.lines().filter_map(|line| line.split_once(' '));
            for (commit, name) in known.filter(|(_, name)| name.to_lowercase() == own) {
                let expected = if name == own {
                    &scene.reviewed
                } else {
                    &scene.strange
                };
                assert_eq!(commit, expected, "{case}: {name}");
            }
            let left = scene.git(&["rev-parse", &format!("refs/tags/{tag}")]);
            assert_eq!(left, scene.git(&["rev-parse", "origin/main"]), "{case}");
            scene.team.bench.restart().await;
            if is_over {
                break;
            }
        }
    }
    assert!(number > 9, "only {number} moments");
}

/// Fra l'elenco e lo scaricamento un collega riscrive il suo branch, e quello di prima sparisce anche dal server.
#[tokio::test]
async fn a_list_that_is_out_of_date_is_asked_again() {
    let scene = Scene::new().await;
    scene.set("topic", &scene.newer);
    let server = scene.team.server.repository("team.git");
    let (before, after) = (scene.newer.clone(), scene.reviewed.clone());
    scene.team.server.meanwhile(move || {
        let list = server.join("packed-refs");
        let content = std::fs::read_to_string(&list).unwrap();
        std::fs::write(&list, content.replace(&before, &after)).unwrap();
        let pruned = std::process::Command::new("git")
            .args(["prune", "--expire=now"])
            .current_dir(&server)
            .status();
        assert!(pruned.unwrap().success());
    });
    scene.fetch().await;
    assert_eq!(scene.shown().await, names([("topic", &scene.reviewed)]));
}

/// Mentre si scarica l'utente invia un branch dal terminale, e ne elimina un altro: ne sa di più lui. Su Linux i nomi li
/// scrive git, che non se ne accorge.
#[cfg(any(windows, target_os = "macos"))]
#[tokio::test]
async fn what_the_user_does_meanwhile_is_newer() {
    let scene = Scene::new().await;
    for name in ["sent", "deleted", "topic"] {
        scene.set(name, &scene.reviewed);
    }
    scene.fetch().await;
    scene.set("topic", &scene.newer);
    scene.set("sent", &scene.strange);
    // Perché `sent` possa portarci l'utente deve avere già quel commit.
    scene
        .bench()
        .terminal(&["fetch", "--quiet", "origin", &scene.newer]);
    let (folder, variables) = {
        let test = &scene.bench().test;
        (test.work_tree().to_owned(), test.variables())
    };
    let newer = scene.newer.clone();
    scene.team.server.meanwhile(move || {
        // Come fa git dopo aver inviato.
        let name = "refs/remotes/origin/";
        let commands = [
            vec!["update-ref".to_owned(), format!("{name}sent"), newer],
            vec![
                "update-ref".to_owned(),
                "-d".to_owned(),
                format!("{name}deleted"),
            ],
        ];
        for command in commands {
            let mut git = std::process::Command::new("git");
            let git = git
                .args(command)
                .current_dir(&folder)
                .envs(variables.clone());
            assert!(git.status().unwrap().success());
        }
    });
    scene.fetch().await;
    let shown = names([("sent", &scene.newer), ("topic", &scene.newer)]);
    assert_eq!(scene.shown().await, shown);
}

/// Un altro programma tiene occupato un file: gli altri branch arrivano, e quello arriva appena si libera.
#[cfg(any(windows, target_os = "macos"))]
#[tokio::test]
async fn a_file_held_by_another_program_is_tried_again() {
    let mut scene = Scene::new().await;
    scene.set("feature/a", &scene.reviewed);
    scene.fetch().await;
    let folder = ".git/refs/remotes/origin/feature";
    let folder = scene.bench().test.work_tree().join(folder);
    for name in ["a.lock", "x.lock"] {
        std::fs::write(folder.join(name), "").unwrap();
    }
    scene.set("feature/a", &scene.newer);
    scene.set("feature/x", &scene.newer);
    scene.set("topic", &scene.newer);
    for _ in 0..2 {
        scene.fetch().await;
        let shown = names([("feature/a", &scene.reviewed), ("topic", &scene.newer)]);
        assert_eq!(scene.shown().await, shown);
        let expected = ["feature/a: not written", "feature/x: not written"];
        assert_eq!(scene.left_out().await, expected);
        scene.restart().await;
    }
    for name in ["a.lock", "x.lock"] {
        std::fs::remove_file(folder.join(name)).unwrap();
    }
    scene.fetch().await;
    let shown = names([
        ("feature/a", &scene.newer),
        ("feature/x", &scene.newer),
        ("topic", &scene.newer),
    ]);
    assert_eq!(scene.shown().await, shown);
    assert_eq!(scene.left_out().await, Vec::<String>::new());
}
