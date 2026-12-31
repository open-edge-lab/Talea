//! Abbandonare un'operazione dopo aver lavorato sui suoi stessi file: ciò che è dell'utente si ritrova.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::abandoning::every_operation;
use super::bench::{
    Bench, abandoned, abandoned_with_choices, conflicts, merge_topic as merge, with_conflict,
};
use super::giving_up::with_more_arrivals;

/// Un conflitto in una cartella che nel mio commit è un file, corretto a mano: si deve poter abbandonare, e ritrovarlo.
#[tokio::test]
async fn a_folder_in_place_of_a_file_can_be_put_aside() {
    let test = TestRepository::with_commit();
    test.write("place/inner.txt", "a\nb\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("place/inner.txt", "TOPIC\nb\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.git(&["rm", "--quiet", "-r", "place"]);
    test.write("place", "now a file\n");
    test.commit("Main");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.call("merge.start", merge("keep")).await;
    let status = bench.status().await;
    let conflicted = status["conflicted"][0]["path"].as_str().unwrap().to_owned();
    bench.test.write(&conflicted, "by hand\n");
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, abandoned_with_choices(false));
    assert_eq!(bench.taken_from_stash(&conflicted), "by hand");
    assert_eq!(bench.picture(), before);
}

/// Corretto a mano, messo in stage e poi eliminato per sbaglio: la correzione è solo in stage.
#[tokio::test]
async fn a_correction_that_is_only_in_the_stage_is_kept() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("merge.start", merge("keep")).await;
    bench.test.write("shared.txt", "by hand\n");
    let path = json!({ "path": "shared.txt" });
    bench.call("conflict.resolve", path).await;
    std::fs::remove_file(bench.test.work_tree().join("shared.txt")).unwrap();
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, abandoned_with_choices(false));
    let kept = bench.test.git(&["show", "stash@{0}^2:shared.txt"]);
    assert_eq!(kept, "by hand");
}

/// Con certe configurazioni git non dice che cosa ha lasciato in un file. Ciò che l'utente ci ha aggiunto e messo in
/// stage non deve sembrare dell'operazione. `index` è quello di [`every_operation`].
async fn staged_work_stays(index: usize, setting: Option<(&str, &str)>) {
    for is_changed in [false, true] {
        let test = with_more_arrivals();
        if let Some((key, value)) = setting {
            test.git(&["config", key, value]);
        }
        let (operation, input) = every_operation(&test)[index].clone();
        let bench = Bench::new(test).await;
        let before = bench.picture();
        start(&bench, operation, input, setting).await;
        if is_changed {
            add_an_hour(&bench);
        }
        let outcome = bench.call("paused.abort", json!({})).await;
        if is_changed {
            assert!(has_the_hour(&bench), "{operation}, {setting:?}");
        } else {
            assert_eq!(outcome, abandoned(false), "{operation}, {setting:?}");
            assert_eq!(bench.picture(), before, "{operation}, {setting:?}");
        }
    }
}

/// Con le patch un rebase comincia solo dal terminale: quelli di Talea usano sempre l'altro metodo.
async fn start(bench: &Bench, operation: &str, input: Value, setting: Option<(&str, &str)>) {
    if setting == Some(WITH_PATCHES) {
        bench.terminal(&["rebase", "topic"]);
    } else {
        bench.call(operation, input).await;
    }
}

const WITH_PATCHES: (&str, &str) = ("rebase.backend", "apply");
const HOUR: &str = "an hour of work";

/// L'utente aggiunge una riga a un file che l'operazione ha portato, e lo mette in stage.
fn add_an_hour(bench: &Bench) {
    let library = bench.text("library.txt").unwrap();
    assert!(library.contains("CORRECTED"));
    let library = library.replace("4\n", &format!("{HOUR}\n"));
    bench.test.write("library.txt", &library);
    bench.test.git(&["add", "library.txt"]);
}

fn has_the_hour(bench: &Bench) -> bool {
    let is_here = bench.text("library.txt").unwrap().contains(HOUR);
    is_here || bench.stashes() > 0 && bench.taken_from_stash("library.txt").contains(HOUR)
}

#[tokio::test]
async fn staged_work_in_a_file_of_a_merge_stays() {
    staged_work_stays(0, None).await;
    staged_work_stays(0, Some(("pull.twohead", "recursive"))).await;
}

#[tokio::test]
async fn staged_work_in_a_file_of_a_rebase_stays() {
    staged_work_stays(1, None).await;
    staged_work_stays(1, Some(WITH_PATCHES)).await;
}

#[tokio::test]
async fn staged_work_in_a_file_of_a_copy_stays() {
    staged_work_stays(2, None).await;
    staged_work_stays(2, Some(("pull.twohead", "recursive"))).await;
}

/// Lo stesso con delle patch, che possono arrivare da un altro computer.
#[tokio::test]
async fn staged_work_in_a_file_of_a_patch_stays() {
    for is_changed in [false, true] {
        let bench = Bench::new(with_more_arrivals()).await;
        let before = bench.picture();
        let patch = [
            "format-patch",
            "--quiet",
            "-1",
            "topic",
            "--output=../patch",
        ];
        bench.terminal(&patch);
        bench.terminal(&["am", "--3way", "../patch"]);
        assert_eq!(bench.status().await["paused"]["kind"], "apply_patches");
        if is_changed {
            add_an_hour(&bench);
        }
        let outcome = bench.call("paused.abort", json!({})).await;
        if is_changed {
            assert!(has_the_hour(&bench));
        } else {
            assert_eq!(outcome, abandoned(false));
            assert_eq!(bench.picture(), before);
        }
    }
}

/// `git merge --autostash` ha messo da parte le mie modifiche, e abbandonando non ci stanno più: lo si dice.
#[tokio::test]
async fn what_git_leaves_in_a_stash_is_told() {
    let bench = Bench::new(with_conflict()).await;
    bench.test.write("README.md", "mine\n");
    bench.terminal(&["merge", "--autostash", "topic"]);
    assert_eq!(bench.text("README.md").unwrap(), "first\n");
    // Durante la pausa ne arrivano altre, nello stesso punto.
    bench.test.write("README.md", "others\n");
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, abandoned(true));
    assert_eq!(bench.taken_from_stash("README.md"), "mine");
}

/// Una parte rinomina un file e lo cambia, l'altra lo elimina. Tenendolo, in stage c'è proprio la versione in arrivo:
/// ciò che ci si scrive dopo è solo nella cartella.
#[tokio::test]
async fn work_on_a_file_renamed_by_one_side_is_kept() {
    for index in 0..3 {
        // In un rebase la versione in arrivo è quella del mio commit.
        let (renaming, deleting) = if index == 1 {
            ("main", "topic")
        } else {
            ("topic", "main")
        };
        let test = TestRepository::with_commit();
        test.write("old.txt", "1\n2\n3\n4\n5\n6\n7\n8\n");
        test.commit("Second");
        test.git(&["branch", "topic"]);
        test.git(&["switch", "--quiet", renaming]);
        test.git(&["mv", "old.txt", "renamed.txt"]);
        test.write("renamed.txt", "1\n2\n3\n4\n5\n6\n7\nCHANGED\n");
        test.commit("Rename");
        test.git(&["switch", "--quiet", deleting]);
        test.git(&["rm", "--quiet", "old.txt"]);
        test.commit("Delete");
        test.git(&["switch", "--quiet", "main"]);
        let (operation, input) = every_operation(&test)[index].clone();
        let bench = Bench::new(test).await;
        let start = bench.picture();
        let paused = bench.call(operation, input).await;
        assert_eq!(paused, conflicts(), "{operation}");
        let kept = json!({ "path": "renamed.txt", "side": "theirs" });
        bench.call("conflict.choose", kept).await;
        let content = bench.text("renamed.txt").unwrap();
        bench
            .test
            .write("renamed.txt", &format!("{content}{HOUR}\n"));
        let outcome = bench.call("paused.abort", json!({})).await;
        assert_eq!(outcome, abandoned_with_choices(false), "{operation}");
        let kept = bench.taken_from_stash("renamed.txt");
        assert!(kept.contains(HOUR), "{operation}");
        assert_eq!(bench.picture(), start, "{operation}");
    }
}

/// Con certe strategie git elenca fra i conflitti risolti anche i file che ha unito da sé.
#[tokio::test]
async fn unstaged_work_in_a_file_joined_by_git_stays() {
    for (index, setting) in [(1, WITH_PATCHES), (2, ("pull.twohead", "recursive"))] {
        let test = with_more_arrivals();
        test.git(&["config", setting.0, setting.1]);
        let (operation, input) = every_operation(&test)[index].clone();
        let bench = Bench::new(test).await;
        start(&bench, operation, input, Some(setting)).await;
        let library = bench.text("library.txt").unwrap();
        let library = library.replace("4\n", &format!("{HOUR}\n"));
        bench.test.write("library.txt", &library);
        bench.call("paused.abort", json!({})).await;
        assert!(has_the_hour(&bench), "{operation}, {setting:?}");
    }
}
