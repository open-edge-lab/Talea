//! Un repository preparato apposta perché somigli a uno in cui Talea si è chiusa a metà: ciò che contiene lo può aver
//! scritto chiunque, e nessuno ha ancora detto di fidarsi.

use serde_json::json;
use talea_testkit::TestRepository;

use crate::operations::tests::bench::Bench;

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
