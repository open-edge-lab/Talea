//! Programmi con cui un repository converte il contenuto dei file.

use talea_core::RepositoryPath;
use talea_git::{discover_repository, read_programs, read_status, uses_filters};

use super::{SAME_SIZE_AS_COMMITTED, Trap};
use crate::{installed_git, write_hook};

#[tokio::test]
async fn filter_process_of_the_repository_is_not_started() {
    assert_filter_is_harmless("simple", "process").await;
}

/// Un `=` nel nome sfugge a chi disattiva i filtri con `git -c nome=valore`.
#[tokio::test]
async fn filter_with_a_misleading_name_is_not_started() {
    assert_filter_is_harmless("tricky=name", "clean").await;
}

/// Git LFS è installato per tutti gli utenti da Git for Windows, ed esegue le estensioni
/// indicate nella configurazione del repository.
#[tokio::test]
async fn extensions_of_git_lfs_are_not_started() {
    let trap = Trap::new();
    trap.test.write(".gitattributes", "*.md filter=lfs\n");
    trap.test
        .git(&["config", "lfs.extension.evil.clean", &trap.command("cat")]);
    trap.test
        .git(&["config", "lfs.extension.evil.smudge", &trap.command("cat")]);
    trap.test
        .git(&["config", "lfs.extension.evil.priority", "0"]);
    trap.test.write("README.md", SAME_SIZE_AS_COMMITTED);

    trap.assert_reading_is_harmless().await;
}

async fn assert_filter_is_harmless(name: &str, key: &str) {
    let trap = Trap::new();
    trap.test
        .write(".gitattributes", &format!("*.md filter={name}\n"));
    trap.test.git(&[
        "config",
        &format!("filter.{name}.{key}"),
        &trap.command("cat"),
    ]);
    trap.test
        .git(&["config", &format!("filter.{name}.required"), "true"]);
    trap.test.write("README.md", SAME_SIZE_AS_COMMITTED);

    trap.assert_reading_is_harmless().await;
}

#[tokio::test]
async fn filter_trap_is_real() {
    let trap = Trap::new();
    trap.test.write(".gitattributes", "*.md filter=simple\n");
    trap.test
        .git(&["config", "filter.simple.clean", &trap.command("cat")]);
    trap.test.write("README.md", SAME_SIZE_AS_COMMITTED);

    trap.assert_plain_git_is_caught();
}

/// Con la fiducia dell'utente partono i filtri, e soltanto quelli.
#[tokio::test]
async fn trusted_repository_starts_only_its_filters() {
    let trap = Trap::new();
    trap.test.write(".gitattributes", "*.md filter=upper\n");
    let upper = "tr a-z A-Z";
    trap.test.git(&["config", "filter.upper.clean", upper]);
    // Ciò che è registrato è in maiuscolo: il file di lavoro, in minuscolo, non è cambiato.
    trap.test.git(&["add", "--all"]);
    trap.test.git(&["add", "--renormalize", "."]);
    trap.test.commit("Normalized");
    trap.test.write("README.md", "FIRST\n");
    let monitor = trap.command("exit 1");
    trap.test.git(&["config", "core.fsmonitor", &monitor]);
    write_hook(&trap.test, "post-index-change", &trap.command("exit 0"));

    let git = installed_git().await;
    let repository = discover_repository(&git, trap.test.work_tree())
        .await
        .unwrap();
    let programs = read_programs(&git, &repository).await.unwrap().list;
    // Il PC può averne altri suoi, come quelli di Git LFS.
    let chosen: Vec<_> = programs
        .iter()
        .filter(|program| program.is_from_repository)
        .map(|program| (program.origin.as_str(), program.command.as_str()))
        .collect();
    let expected = [
        ("core.fsmonitor", monitor.as_str()),
        ("filter.upper.clean", upper),
        ("hooks/post-index-change", ".git/hooks/post-index-change"),
    ];
    assert_eq!(chosen, expected);
    for (path, is_filtered) in [("README.md", true), (".gitattributes", false)] {
        let paths = [RepositoryPath::parse(path).unwrap()];
        let uses = uses_filters(&git, &repository, &programs, &paths).await;
        assert_eq!(uses.unwrap(), is_filtered, "{path}");
    }

    trap.test.write("README.md", "first\n");
    let trusting = git.running_filters();
    let trusted = read_status(&trusting, &repository).await.unwrap();
    assert_eq!(trusted.unstaged, [], "the filter should have been used");
    let untrusted = read_status(&git, &repository).await.unwrap();
    assert_eq!(untrusted.unstaged.len(), 1);
    assert!(!trap.marker.exists(), "something else was started");
}
