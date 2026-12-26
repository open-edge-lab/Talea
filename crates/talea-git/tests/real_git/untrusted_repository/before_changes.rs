//! Letture che preparano una modifica: si fanno anche prima che l'utente si fidi del repository.

use talea_core::{AnyBranch, CommitId, ReferenceName, RepositoryPath};
use talea_git::{
    Arrival, StagedFile, can_follow_folders, count_only_in_branch, count_published,
    discover_repository, find_overwritten, list_stashes, propose_merge_message,
    read_branch_settings, read_editor, read_merge_base, read_status, stash_files,
};

use super::super::installed_git;
use super::Trap;

/// Due branch in conflitto, uno stash e tutti i programmi che la configurazione può indicare.
fn trap_in_every_setting() -> Trap {
    let trap = Trap::new();
    let git = |arguments: &[&str]| trap.test.git(arguments);
    trap.test
        .write(".gitattributes", "*.md diff=evil merge=evil\n");
    trap.test.commit("Attributes");
    git(&["switch", "--quiet", "--create", "topic"]);
    trap.test.write("README.md", "topic\n");
    trap.test.write("added.md", "topic\n");
    trap.test.commit("Topic");
    git(&["switch", "--quiet", "main"]);
    trap.test.write("README.md", "stashed\n");
    git(&["stash", "--quiet"]);
    trap.test.write("README.md", "main\n");
    trap.test.commit("Main");
    trap.test
        .git_expecting_failure(&["merge", "--quiet", "topic"]);
    git(&["config", "log.showSignature", "true"]);
    git(&["config", "gpg.program", &trap.program("exit 1")]);
    git(&["config", "core.fsmonitor", &trap.command("exit 1")]);
    for setting in [
        "diff.evil.textconv",
        "diff.evil.command",
        "diff.external",
        "merge.evil.driver",
        "core.alternateRefsCommand",
        "core.pager",
        "core.editor",
    ] {
        git(&["config", setting, &trap.command("cat")]);
    }
    trap
}

#[tokio::test]
async fn nothing_is_started_while_preparing_a_change() {
    let trap = trap_in_every_setting();
    let git = installed_git().await;
    let repository = discover_repository(&git, trap.test.work_tree())
        .await
        .unwrap();
    let topic = CommitId::parse(&trap.test.git(&["rev-parse", "topic"])).unwrap();
    let name = ReferenceName::parse("topic").unwrap();
    let readme = RepositoryPath::parse("README.md").unwrap();

    let stashes = list_stashes(&git, &repository).await.unwrap();
    let files = stash_files(&git, &repository, stashes[0]).await.unwrap();
    assert_eq!(files, ["README.md".to_owned()].into());
    let alone = count_only_in_branch(&git, &repository, &name).await;
    assert_eq!(alone.unwrap(), 1);
    let published = count_published(&git, &repository, "refs/heads/topic").await;
    assert_eq!(published.unwrap(), 0);
    read_branch_settings(&git, &repository, &name)
        .await
        .unwrap();
    let base = read_merge_base(&git, &repository, topic).await.unwrap();
    let commit = |id: CommitId| id.to_string();
    let arrivals = [
        Arrival::Whole {
            commit: commit(topic),
        },
        Arrival::Change {
            from: commit(base.unwrap()),
            to: commit(topic),
        },
        Arrival::Replay {
            onto: commit(topic),
            tip: "HEAD".to_owned(),
        },
        Arrival::Merge { commit: topic },
    ];
    // L'unione in conflitto ha già scritto il file nuovo.
    let overwritten = find_overwritten(&git, &repository, &arrivals).await;
    assert_eq!(overwritten.unwrap(), ["added.md"]);
    let can_follow = can_follow_folders(&git, &repository, &arrivals).await;
    assert!(can_follow.unwrap());
    let conflict = StagedFile::read_conflict(&git, &repository, &readme).await;
    assert_eq!(conflict.unwrap().path(), &readme);
    let status = read_status(&git, &repository).await.unwrap();
    assert_eq!(status.conflicted.len(), 1);
    let branch = AnyBranch::Local { name };
    let message = propose_merge_message(&git, &repository, &branch, topic).await;
    assert_eq!(message.unwrap().trim_end(), "Merge branch 'topic'");
    // L'editor del repository lo sceglie chi lo ha scritto: conta solo quello dell'utente.
    let editor = read_editor(&git, &repository).await.unwrap();
    assert!(!editor.is_some_and(|editor| editor.contains("program-was-started")));
    assert!(!trap.marker.exists(), "reading started a program");

    trap.test.git(&["log", "-1", "--patch"]);
    assert!(trap.marker.exists(), "the trap itself does not work");
}
