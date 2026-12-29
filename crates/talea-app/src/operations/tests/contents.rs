//! Contenuti che git cambia passando dai filtri: tornano i byte di prima.

use serde_json::json;
use talea_testkit::TestRepository;

use super::bench::{Bench, conflicts, done, merge_topic as merge, with_topic, with_two_stories};
use super::trust::switch_to_topic;

const NOTEBOOK: &str = "code\nmore code\noutput of a night of computing\n";

/// Un filtro che non si può invertire, come `nbstripout`: toglie i risultati dei calcoli da ciò che si registra,
/// e li lascia nel file.
fn strip_outputs(test: &TestRepository) {
    let global = test.global_config();
    let global = global.to_str().unwrap().to_owned();
    for (key, value) in [
        ("filter.strip.clean", "sed -e /^output/d"),
        ("filter.strip.smudge", "cat"),
    ] {
        test.git(&["config", "--file", &global, key, value]);
    }
    test.write(".gitattributes", "*.nb filter=strip\n");
}

/// Il notebook c'è solo nel branch che si lascia, o è nuovo.
async fn stripped_outputs(is_tracked: bool) {
    let test = with_topic();
    strip_outputs(&test);
    if is_tracked {
        test.write("work.nb", "code\n");
    }
    test.commit("Notebooks");
    test.write("work.nb", NOTEBOOK);
    // Una modifica d'intralcio al cambio di branch.
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    let bench = Bench::new(test).await;
    bench.trust().await;
    let outcome = bench
        .call("branch.switch", switch_to_topic("put_aside"))
        .await;
    let mut expected = done(is_tracked);
    if is_tracked {
        // Nello stash i risultati non ci sono: chiudendo Talea resterebbero solo nel cestino.
        expected["keptInTrash"] = json!(["work.nb"]);
    }
    assert_eq!(outcome, expected);
    if is_tracked {
        // Il file non c'è nell'altro branch: le modifiche restano da parte, e tornano annullando.
        bench.call("undo.last", json!({})).await;
    }
    assert_eq!(bench.text("work.nb").unwrap(), NOTEBOOK);
}

/// Il notebook c'è in tutti e due i branch, e `topic` non lo tocca: tornando deve essere identico, anche se le
/// modifiche si fermano nello stash e le riprende l'utente.
async fn unrelated_notebook(is_conflicting: bool) {
    let test = TestRepository::with_commit();
    strip_outputs(&test);
    test.write("work.nb", "code\n");
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Notebooks");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("work.nb", NOTEBOOK);
    let mine = if is_conflicting {
        "MINE\nb\nc\nd\ne\nf\ng\nh\n"
    } else {
        "a\nb\nc\nd\ne\nf\ng\nMINE\n"
    };
    test.write("shared.txt", mine);
    let bench = Bench::new(test).await;
    bench.trust().await;
    let outcome = bench
        .call("branch.switch", switch_to_topic("put_aside"))
        .await;
    let mut expected = done(is_conflicting);
    if is_conflicting {
        // Se Talea si chiudesse prima che l'utente le riprenda, nello stash i risultati non ci sarebbero.
        expected["keptInTrash"] = json!(["work.nb"]);
    }
    assert_eq!(outcome, expected);
    if is_conflicting {
        let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
        let popped = bench.call("stash.pop", json!({ "stash": stash })).await;
        assert_eq!(popped, conflicts());
    }
    assert_eq!(bench.text("work.nb").unwrap(), NOTEBOOK);
}

#[tokio::test]
async fn outputs_of_a_changed_notebook_come_back() {
    stripped_outputs(true).await;
}

#[tokio::test]
async fn outputs_of_a_new_notebook_come_back() {
    stripped_outputs(false).await;
}

#[tokio::test]
async fn a_notebook_that_nobody_touched_comes_back_whole() {
    unrelated_notebook(false).await;
}

#[tokio::test]
async fn a_notebook_left_in_a_stash_comes_back_whole() {
    unrelated_notebook(true).await;
}

/// Nomi annunciati, file vuoti, permessi di esecuzione e collegamenti scritti come testo.
#[tokio::test]
async fn every_content_comes_back() {
    let test = with_two_stories();
    test.write("emptied.txt", "content\n");
    test.write("script.sh", "#!/bin/sh\n");
    test.write("link", "README.md");
    test.git(&["add", "--all"]);
    test.git(&["config", "core.symlinks", "false"]);
    let object = test.git(&["hash-object", "link"]);
    let entry = format!("120000,{object},link");
    test.git(&["update-index", "--cacheinfo", &entry]);
    test.git(&["commit", "--quiet", "--message", "Contents"]);
    test.write("emptied.txt", "");
    test.write("empty-new.txt", "");
    test.git(&["update-index", "--chmod=+x", "script.sh"]);
    test.write("script.sh", "#!/bin/sh\necho changed\n");
    test.write("link", "shared.txt");
    test.write("announced.txt", "announced\n");
    test.git(&["add", "--intent-to-add", "announced.txt"]);
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    let bench = Bench::new(test).await;
    let known = |bench: &Bench| {
        let names = [
            "emptied.txt",
            "empty-new.txt",
            "script.sh",
            "link",
            "announced.txt",
        ];
        names.map(|name| bench.text(name))
    };
    let before = known(&bench);
    let modes = |bench: &Bench| {
        bench
            .test
            .git(&["ls-files", "--stage", "script.sh", "link"])
            .lines()
            .map(|line| line[..6].to_owned())
            .collect::<Vec<_>>()
    };
    let known_modes = modes(&bench);
    let outcome = bench.call("merge.start", merge("put_aside")).await;
    assert_eq!(outcome, done(false));
    assert_eq!(known(&bench), before);
    assert_eq!(modes(&bench), known_modes);
    bench.call("undo.last", json!({})).await;
    assert_eq!(known(&bench), before);
    assert_eq!(modes(&bench), known_modes);
}

/// Rinomina che cambia solo le maiuscole, messa da parte e ripresa: anche sul disco resta il nome nuovo.
#[tokio::test]
async fn a_rename_that_only_changes_case_comes_back() {
    for (from, to) in [("README.md", "readme.md"), ("notes.txt", "Notes.txt")] {
        let test = with_two_stories();
        test.write("notes.txt", "first\n");
        test.commit("Notes");
        test.git(&["mv", from, "moving"]);
        test.git(&["mv", "moving", to]);
        test.write(to, "first\nmine\n");
        let bench = Bench::new(test).await;
        let has_new_name = || {
            let files = std::fs::read_dir(bench.test.work_tree()).unwrap();
            let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
            let names = names.filter(|name| [from, to].contains(&name.as_str()));
            names.collect::<Vec<_>>() == [to]
        };
        let before = bench.test.git(&["ls-files", "--stage"]);
        let outcome = bench.call("merge.start", merge("put_aside")).await;
        assert_eq!(outcome, done(false));
        assert_eq!(bench.text(to).unwrap(), "first\nmine\n");
        let names = bench.test.git(&["ls-files"]);
        assert!(names.contains(to) && !names.contains(from), "{names}");
        assert!(has_new_name(), "{to}");
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.test.git(&["ls-files", "--stage"]), before);
        assert_eq!(bench.text(to).unwrap(), "first\nmine\n");
        assert!(has_new_name(), "{to}");
    }
}

/// `topic` dà un altro nome a un file che l'utente ha modificato: le modifiche vanno lì, e il vecchio non torna.
#[tokio::test]
async fn a_changed_file_that_has_another_name() {
    let test = TestRepository::with_commit();
    test.write("notes.txt", "one\ntwo\nthree\nfour\n");
    test.commit("Notes");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.git(&["mv", "notes.txt", "diary.txt"]);
    test.commit("Rename");
    test.git(&["switch", "--quiet", "main"]);
    test.write("notes.txt", "one\ntwo\nthree\nfour\nmine\n");
    let bench = Bench::new(test).await;
    let input = || switch_to_topic("put_aside");
    let outcome = bench.there_and_back("branch.switch", input()).await;
    assert_eq!(outcome, done(false));
    bench.call("branch.switch", input()).await;
    assert_eq!(bench.text("notes.txt"), None);
    assert!(bench.text("diary.txt").unwrap().ends_with("mine\n"));
}

/// `topic` cambia solo le maiuscole di un file che l'utente ha modificato.
#[tokio::test]
async fn a_changed_file_whose_name_changes_case() {
    let test = TestRepository::with_commit();
    test.write("Notes.txt", "one\ntwo\nthree\nfour\n");
    test.commit("Notes");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.git(&["mv", "Notes.txt", "notes.tmp"]);
    test.git(&["mv", "notes.tmp", "notes.txt"]);
    test.commit("Lowercase");
    test.git(&["switch", "--quiet", "main"]);
    test.write("Notes.txt", "one\ntwo\nthree\nfour\nmine\n");
    let bench = Bench::new(test).await;
    let before = bench.test.git(&["ls-files", "--stage"]);
    let keep = bench.call("branch.switch", switch_to_topic("keep")).await;
    assert_eq!(keep["kind"], "blocked");
    let input = switch_to_topic("put_aside");
    assert_eq!(bench.call("branch.switch", input).await, done(false));
    assert!(bench.text("notes.txt").unwrap().ends_with("mine\n"));
    bench.call("undo.last", json!({})).await;
    assert!(bench.text("Notes.txt").unwrap().ends_with("mine\n"));
    assert_eq!(bench.test.git(&["ls-files", "--stage"]), before);
}

/// Lo stesso, quando a cambiare nome è l'utente, che poi ci ripensa.
#[tokio::test]
async fn a_new_case_can_be_discarded() {
    let test = TestRepository::with_commit();
    test.git(&["mv", "README.md", "readme.tmp"]);
    test.git(&["mv", "readme.tmp", "readme.md"]);
    let bench = Bench::new(test).await;
    bench.there_and_back("discard.all", json!({})).await;
    bench.call("discard.all", json!({})).await;
    assert_eq!(bench.text("README.md").as_deref(), Some("first\n"));
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
}

/// Un file ignorato che si distingue da quello in arrivo solo per le maiuscole.
#[cfg(windows)]
#[tokio::test]
async fn an_ignored_file_that_differs_by_case() {
    use talea_core::ErrorCode;

    let test = TestRepository::with_commit();
    std::fs::write(test.parent().join("ignored"), "*.env\n").unwrap();
    test.git(&["config", "core.excludesFile", "../ignored"]);
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("config/settings.env", "example\n");
    test.git(&["add", "--force", "--all"]);
    test.git(&["commit", "--quiet", "--message", "Example"]);
    test.git(&["switch", "--quiet", "main"]);
    test.write("main.txt", "main\n");
    test.commit("Main");
    test.write("Config/Settings.env", "password=mine\n");
    let topic = test.git(&["rev-parse", "topic"]);
    let bench = Bench::new(test).await;
    let copy = json!({ "commit": topic, "localChanges": "keep" });
    for (name, input) in [
        ("merge.start", merge("keep")),
        ("commit.cherry_pick", copy),
        ("branch.switch", switch_to_topic("keep")),
    ] {
        let refused = bench.refused(name, input).await;
        assert_eq!(refused, ErrorCode::FilesInTheWay, "{name}");
    }
}
