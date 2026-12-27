//! Ciò che l'utente crea, o mette in stage, mentre lavora un comando che poi non riesce.

use serde_json::json;

use super::bench::{
    Bench, blocked, done, merge_topic as merge, rebase_topic as rebase, with_topic,
    with_two_stories,
};
use super::meanwhile::{WAIT, WRITTEN, call_and_act};

/// Anche l'editor può mettere in stage da sé ciò che si salva.
#[tokio::test]
async fn files_staged_in_the_meantime_stay() {
    let bench = Bench::new(with_two_stories()).await;
    bench.user_hook("pre-merge-commit", &format!("{WAIT}; exit 1"));
    let outcome = call_and_act(&bench, "merge.start", merge("keep"), || {
        bench.test.write("README.md", WRITTEN);
        bench.test.write("mine.txt", WRITTEN);
        bench.terminal(&["add", "."]);
    });
    assert_eq!(outcome.await.unwrap()["kind"], "refused");
    for name in ["README.md", "mine.txt"] {
        assert_eq!(bench.text(name).as_deref(), Some(WRITTEN), "{name}");
    }
    // Quelli dell'unione se ne sono andati.
    assert_eq!(bench.text("topic.txt"), None);
    assert!(bench.text("shared.txt").unwrap().starts_with("a\n"));
    assert_eq!(bench.trashed(), "");
}

/// Una versione dell'utente al posto di quella unita: non è quella che ha scritto git, e resta dov'è.
#[tokio::test]
async fn an_arriving_file_staged_in_the_meantime_stays() {
    let bench = Bench::new(with_two_stories()).await;
    bench.user_hook("pre-merge-commit", &format!("{WAIT}; exit 1"));
    let outcome = call_and_act(&bench, "merge.start", merge("keep"), || {
        bench.test.write("shared.txt", WRITTEN);
        bench.terminal(&["add", "shared.txt"]);
    });
    assert_eq!(outcome.await.unwrap()["kind"], "refused");
    assert_eq!(bench.text("shared.txt").as_deref(), Some(WRITTEN));
    assert_eq!(bench.text("topic.txt"), None);
    assert_eq!(bench.trashed(), "");
}

/// Con una strategia scelta dall'utente git non ricorda il risultato: non si sa chi l'ha scritta, ma nulla va perso.
#[tokio::test]
async fn a_version_of_unknown_origin_is_in_the_trash() {
    let test = with_two_stories();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMAIN\n");
    test.commit("Another line");
    test.git(&["config", "branch.main.mergeOptions", "--strategy=resolve"]);
    let bench = Bench::new(test).await;
    bench.trust().await;
    bench.user_hook("pre-merge-commit", &format!("{WAIT}; exit 1"));
    let outcome = call_and_act(&bench, "merge.start", merge("keep"), || {
        bench.test.write("shared.txt", WRITTEN);
        bench.terminal(&["add", "shared.txt"]);
    });
    assert_eq!(outcome.await.unwrap()["kind"], "refused");
    assert!(bench.text("shared.txt").unwrap().starts_with("a\n"));
    let discarded = bench.test.parent().join("trash/shared.txt");
    assert_eq!(std::fs::read_to_string(discarded).unwrap(), WRITTEN);
}

/// Git si rifiuta proprio perché l'utente ha appena rimesso una versione di prima, che lui conosce già: non l'ha
/// scritta il comando.
#[tokio::test]
async fn an_older_version_put_back_by_the_user_stays() {
    let test = with_two_stories();
    let older = String::from_utf8(test.read("shared.txt").unwrap()).unwrap();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nLAST\n");
    test.commit("Last line");
    let bench = Bench::new(test).await;
    bench.user_hook("pre-rebase", WAIT);
    let outcome = call_and_act(&bench, "rebase.start", rebase("keep"), || {
        bench.test.write("shared.txt", &older);
    });
    assert_eq!(outcome.await, Ok(blocked(&["shared.txt"])));
    assert_eq!(bench.text("shared.txt"), Some(older));
    assert_eq!(bench.trashed(), "");
}

/// Se nessuno ha toccato lo stage, i file che uniscono due versioni li ha scritti git: nel cestino non servono.
#[tokio::test]
async fn merged_files_do_not_fill_the_trash() {
    // Con `true` sul disco i fine riga sono quelli di Windows, nei commit no.
    for line_endings in ["false", "true"] {
        let test = with_two_stories();
        test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMAIN\n");
        test.commit("Another line");
        test.git(&["config", "core.autocrlf", line_endings]);
        for name in ["README.md", "main.txt", "shared.txt"] {
            std::fs::remove_file(test.work_tree().join(name)).unwrap();
        }
        test.git(&["checkout", "--quiet", "."]);
        let bench = Bench::new(test).await;
        let before = bench.picture();
        bench.user_hook("pre-merge-commit", "exit 1");
        let outcome = bench.call("merge.start", merge("keep")).await;
        assert_eq!(outcome["kind"], "refused");
        assert_eq!(bench.picture(), before);
        assert_eq!(bench.trashed(), "");
    }
}

/// Il loro contenuto git lo conosce, ma non li ha scritti lui.
#[tokio::test]
async fn copies_and_empty_files_stay() {
    let test = with_two_stories();
    test.git(&["switch", "--quiet", "topic"]);
    test.write("other/__init__.py", "");
    test.commit("Package");
    test.git(&["switch", "--quiet", "main"]);
    let bench = Bench::new(test).await;
    bench.user_hook("pre-merge-commit", &format!("{WAIT}; exit 1"));
    let outcome = call_and_act(&bench, "merge.start", merge("keep"), || {
        bench
            .test
            .write("copy.md", &bench.text("README.md").unwrap());
        bench.test.write("mine/__init__.py", "");
    });
    assert_eq!(outcome.await.unwrap()["kind"], "refused");
    assert_eq!(bench.text("copy.md"), bench.text("README.md"));
    assert_eq!(bench.text("mine/__init__.py").as_deref(), Some(""));
    assert_eq!(bench.text("other/__init__.py"), None);
}

/// È git a rifiutarsi, perché l'utente ha appena salvato uno dei file in arrivo: non ha scritto nulla.
#[tokio::test]
async fn a_file_that_makes_git_refuse_stays() {
    for name in ["shared.txt", "topic.txt"] {
        let bench = Bench::new(with_two_stories()).await;
        bench.user_hook("pre-rebase", WAIT);
        let outcome = call_and_act(&bench, "rebase.start", rebase("keep"), || {
            bench.test.write(name, WRITTEN);
        });
        assert_eq!(outcome.await, Ok(blocked(&[name])));
        assert_eq!(bench.text(name).as_deref(), Some(WRITTEN));
        assert_eq!(bench.trashed(), "");
    }
}

/// Un branch creato dove ci si trova non cambia nessun file: ciò che è cambiato lo ha salvato l'utente.
#[tokio::test]
async fn a_new_branch_right_here_is_kept() {
    let test = with_topic();
    let start = test.git(&["rev-parse", "HEAD"]);
    let bench = Bench::new(test).await;
    bench.user_hook("post-checkout", &format!("{WAIT}; exit 1"));
    let input = json!({ "name": "fresh", "start": start, "switch": "keep" });
    let outcome = call_and_act(&bench, "branch.create", input, || {
        bench.test.write("README.md", WRITTEN);
    });
    assert_eq!(outcome.await, Ok(done(false)));
    assert_eq!(bench.text("README.md").as_deref(), Some(WRITTEN));
    let current = bench.test.git(&["branch", "--show-current"]);
    assert_eq!(current, "fresh");
}

/// Un commit rifiutato, mentre l'utente corregge e mette in stage un file che non ne faceva parte.
#[tokio::test]
async fn a_refused_commit_does_not_bring_back_an_older_version() {
    let test = with_two_stories();
    test.write("main.txt", "ready\n");
    test.git(&["add", "main.txt"]);
    test.write("README.md", "older\n");
    let bench = Bench::new(test).await;
    bench.user_hook("pre-commit", &format!("{WAIT}; exit 1"));
    let input = json!({ "message": "Refused", "files": [] });
    let outcome = call_and_act(&bench, "commit.create", input, || {
        bench.test.write("README.md", WRITTEN);
        bench.terminal(&["add", "README.md"]);
    });
    assert_eq!(outcome.await.unwrap()["kind"], "refused");
    assert_eq!(bench.text("README.md").as_deref(), Some(WRITTEN));
    assert_eq!(bench.test.git(&["show", ":README.md"]), WRITTEN.trim());
}
