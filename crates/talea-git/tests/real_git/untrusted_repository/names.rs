//! Nomi e percorsi che, usati sul disco, porterebbero fuori dal repository.

use std::time::Duration;

use talea_core::{ChangedLines, CommitId};
use talea_git::{discover_repository, read_commit_files, read_commit_line_counts, read_references};
use talea_testkit::TestRepository;

use crate::installed_git;

/// Su Windows una cartella di un commit può chiamarsi `C:\altrove`. Se si chiamasse
/// `\\server\cartella`, cercarla sul disco farebbe contattare quel server: basta sfogliare un
/// repository clonato.
#[tokio::test]
async fn names_in_a_commit_are_not_looked_up_on_the_disk() {
    let test = TestRepository::with_commit();
    let outside = test.parent().join("outside");
    std::fs::create_dir(&outside).unwrap();
    // Se git leggesse questo file, quelli della cartella gli sembrerebbero binari.
    std::fs::write(outside.join(".gitattributes"), "* -diff\n").unwrap();
    let commit = |content: &str, parent: &str| {
        let blob = test.git_reading(&["hash-object", "-w", "--stdin"], content);
        let folder = test.git_reading(&["mktree"], &format!("100644 blob {blob}\tx.txt\n"));
        let entry = format!("40000 tree {folder}\t{}\0", outside.display());
        let tree = test.git_reading(&["mktree", "-z"], &entry);
        test.git(&["commit-tree", &tree, "-p", parent, "-m", "Outside"])
    };
    let first = commit("one\n", "HEAD");
    let last = commit("two\n", &first);

    let git = installed_git().await;
    let repository = discover_repository(&git, test.work_tree()).await.unwrap();
    let id = CommitId::parse(&last).unwrap();
    let files = read_commit_files(&git, &repository, id, None)
        .await
        .unwrap();
    let counts = read_commit_line_counts(&git, &repository, id, None)
        .await
        .unwrap();

    assert_eq!(files.len(), 1);
    let lines = ChangedLines {
        added: 1,
        removed: 1,
    };
    assert_eq!(counts[0].lines, Some(lines), "a file outside was read");
    let plain = test.git(&["diff-tree", "-r", "--numstat", &first, &last]);
    assert!(plain.starts_with("-\t-"), "the trap itself does not work");
}

/// Il percorso di una cartella di lavoro sta fra i dati di git: può indicare un altro computer, che
/// `git worktree list` contatterebbe.
#[tokio::test]
async fn work_trees_on_another_computer_are_not_asked_for() {
    let test = TestRepository::with_commit();
    let head = test.git(&["rev-parse", "HEAD"]);
    test.write(".git/worktrees/far/commondir", "../..\n");
    test.write(".git/worktrees/far/HEAD", &format!("{head}\n"));
    let git = installed_git().await;
    let repository = discover_repository(&git, test.work_tree()).await.unwrap();

    // Indirizzo riservato alla documentazione: nessuno risponde. Windows lo raggiunge in più modi.
    for start in ["//", "///", "/??/UNC/", "//?/UNC/"] {
        let path = format!("{start}192.0.2.1/share/.git\n");
        test.write(".git/worktrees/far/gitdir", &path);
        let reading = read_references(&git, &repository);
        let answered = tokio::time::timeout(Duration::from_secs(5), reading).await;

        let references = answered.expect("the other computer was contacted").unwrap();
        assert_eq!(references.work_trees, [], "{path}");
        assert_eq!(references.branches.len(), 1);
    }
}
