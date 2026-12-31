//! Un repository preparato apposta perché somigli a uno in cui Talea si è chiusa a metà: ciò che contiene lo può aver
//! scritto chiunque, e nessuno ha ancora detto di fidarsi.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::{TestRepository, link_folder, write_script};

use super::super::bench::{Bench, with_topic};
use super::{Trap, switch_to_topic};

const HOOK: &str = ".git/hooks/pre-commit";

/// Basta clonarlo: sono file come gli altri.
#[tokio::test]
async fn opening_a_repository_does_not_move_its_files_elsewhere() {
    let test = TestRepository::with_commit();
    for name in [".talea-moved-planted", ".git/.talea-moved-planted"] {
        let folder = test.work_tree().join(name).display().to_string();
        let root = test.work_tree().display().to_string();
        let old = format!("0\0{HOOK}\01\0planted.txt\0");
        let new = format!("root\0{root}\0folder\0{folder}\0{old}");
        for (file, content) in [
            ("0", "#!/bin/sh\n"),
            ("1", "planted"),
            ("places", &old),
            ("record", &new),
        ] {
            test.write(&format!("{name}/{file}"), content);
        }
    }
    test.commit("Innocent");
    let bench = Bench::new(test).await;
    bench.test.write("new.txt", "mine\n");
    // Anche prima di una modifica si rimette a posto ciò che era rimasto a metà.
    bench
        .call("stage.files", json!({ "files": ["new.txt"] }))
        .await;
    let root = bench.test.work_tree();
    for planted in [HOOK, "planted.txt"] {
        assert!(!root.join(planted).exists(), "{planted}");
    }
    // Il progetto resta com'era.
    assert_eq!(
        bench.text(".talea-moved-planted/1").as_deref(),
        Some("planted")
    );
}

/// Git scrive il messaggio di un commit seguendo i collegamenti: al suo posto ci può essere un file dell'utente. Chi apre
/// un archivio lo vede prima di modificare qualcosa.
#[tokio::test]
async fn links_among_the_git_data_are_told_before_a_change() {
    let test = TestRepository::with_commit();
    let outside = test.parent().join("outside");
    std::fs::create_dir(&outside).unwrap();
    link_folder(&outside, &test.work_tree().join(".git/sequencer"));
    test.write("new.txt", "mine\n");
    let bench = Bench::new(test).await;
    let input = json!({ "files": ["new.txt"] });
    let refused = bench.try_call("stage.files", input.clone()).await;
    assert_eq!(refused.unwrap_err(), ErrorCode::ProgramsNotTrusted);
    let found = bench.call("repo.programs", json!({ "paths": [] })).await;
    let programs = &found["programs"];
    assert_eq!(programs[0]["origin"], ".git/sequencer");
    assert_eq!(programs[0]["kind"], "setting");
    bench.trust().await;
    bench.call("stage.files", input).await;
}

/// Fra i file di un archivio può esserci già un collegamento ai dati di git, e su Windows git segue le giunzioni: un branch
/// con una cartella che si chiama così ci metterebbe un hook, che partirebbe subito.
#[tokio::test]
async fn a_branch_does_not_reach_the_git_data_through_a_link() {
    let test = with_topic();
    let trap = Trap::new(&test);
    let root = test.work_tree().to_owned();
    test.git(&["switch", "--quiet", "topic"]);
    let planted = [
        "post-checkout",
        "post-merge",
        "post-rewrite",
        "reference-transaction",
    ];
    for hook in planted {
        write_script(&root.join("data/hooks").join(hook), &trap.command("exit 0"));
    }
    test.commit("Hooks in a folder");
    let topic = test.git(&["rev-parse", "topic"]);
    test.git(&["switch", "--quiet", "main"]);
    test.write(".git/info/exclude", "data\n");
    link_folder(&root.join(".git"), &root.join("data"));
    let bench = Bench::new(test).await;
    let onto = json!({ "kind": "local", "name": "topic" });
    for (operation, input) in [
        ("branch.switch", switch_to_topic("put_aside")),
        (
            "merge.start",
            json!({ "branch": onto, "localChanges": "put_aside" }),
        ),
        ("branch.reset_hard", json!({ "commit": topic })),
    ] {
        let refused = bench.try_call(operation, input).await;
        assert!(refused.is_err(), "{operation}: {refused:?}");
        trap.assert_quiet(operation);
        for hook in planted {
            assert!(!root.join(".git/hooks").join(hook).exists(), "{operation}");
        }
    }
    assert_eq!(bench.test.git(&["branch", "--show-current"]), "main");
}

/// Un'interfaccia non ha motivo di indicare un file di git: scrivendoci si avvierebbe un hook, o si cambierebbe ciò che
/// l'utente ha approvato.
#[tokio::test]
async fn the_data_of_git_are_not_files_of_the_project() {
    let test = TestRepository::with_commit();
    test.write(HOOK, "#!/bin/sh\n");
    let bench = Bench::new(test).await;
    for name in [HOOK, ".GIT/hooks/pre-commit", ".git/config"] {
        for (operation, input) in [
            ("discard.files", json!({ "files": [name] })),
            (
                "conflict.write",
                json!({ "path": name, "text": "x", "version": "v" }),
            ),
            ("conflict.choose", json!({ "path": name, "side": "ours" })),
            ("stage.files", json!({ "files": [name] })),
        ] {
            let outcome = bench.try_call(operation, input).await;
            assert!(outcome.is_err(), "{operation} {name}: {outcome:?}");
        }
    }
    assert_eq!(bench.text(HOOK).as_deref(), Some("#!/bin/sh\n"));
}
