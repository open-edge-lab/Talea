//! Letture che preparano una modifica: si fanno anche prima che l'utente si fidi del repository.

use talea_core::{AnyBranch, CommitId, ReferenceName, RepositoryPath};
use talea_git::{
    Arrival, MergeSource, Replayed, StagedFile, can_follow_folders, count_only_in_branch,
    count_own_commits, count_published, count_unreachable, discover_repository, find_overwritten,
    find_overwritten_by_first, list_stashes, propose_merge_message, read_branch_settings,
    read_difference, read_editor, read_hidden, read_merge_bases, read_patched, read_status,
    read_touched, read_touched_by_merge, read_unregistered, registered_names, staged_as_in,
    stash_files,
};

use super::super::installed_git;
use super::Trap;

/// Due branch in conflitto, uno stash e tutti i programmi che la configurazione può indicare.
pub fn trap_in_every_setting() -> Trap {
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

/// Per riconoscere il lavoro dell'utente si confrontano anche file nascosti, patch e altre cartelle.
#[tokio::test]
async fn nothing_is_started_while_looking_for_local_work() {
    let trap = trap_in_every_setting();
    let run = |arguments: &[&str]| trap.test.git(arguments);
    let folder = trap.test.parent().join("linked");
    run(&[
        "worktree",
        "add",
        "--quiet",
        "--detach",
        folder.to_str().unwrap(),
    ]);
    std::fs::write(folder.join("notes.txt"), "notes\n").unwrap();
    let git_folder = trap.test.work_tree().join(".git");
    std::fs::create_dir(git_folder.join("rebase-apply")).unwrap();
    let patch = run(&["format-patch", "-1", "topic", "--stdout", "--no-ext-diff"]);
    std::fs::write(git_folder.join("rebase-apply/patch"), patch + "\n").unwrap();
    let topic = CommitId::parse(&run(&["rev-parse", "topic"])).unwrap();
    let main = CommitId::parse(&run(&["rev-parse", "main"])).unwrap();
    // Solo adesso: prima li avvierebbe chi prepara la prova.
    std::fs::create_dir_all(git_folder.join("info")).unwrap();
    std::fs::write(git_folder.join("info/attributes"), "* filter=evil\n").unwrap();
    for setting in [
        "filter.evil.clean",
        "filter.evil.smudge",
        "filter.evil.process",
    ] {
        run(&["config", setting, &trap.command("cat")]);
    }
    if trap.marker.exists() {
        std::fs::remove_file(&trap.marker).unwrap();
    }

    let git = installed_git().await;
    let repository = discover_repository(&git, trap.test.work_tree())
        .await
        .unwrap();
    let none = Vec::<String>::new();
    assert_eq!(read_hidden(&git, &repository).await.unwrap(), none);
    let new = read_unregistered(&git, &folder).await.unwrap();
    assert_eq!(new, ["notes.txt"]);
    let expected = ["README.md", "added.md"].map(str::to_owned).into();
    let patched = read_patched(&git, &repository).await.unwrap();
    assert_eq!(patched.brought, expected);
    let touched = read_touched(&git, &repository, None, topic).await.unwrap();
    assert_eq!(touched.brought, expected);
    let different = read_difference(&git, &repository, main, topic).await;
    assert_eq!(different.unwrap(), expected);
    let known = registered_names(&git, &repository, topic, &["added.md", "other.md"]).await;
    assert_eq!(known.unwrap(), ["added.md"]);
    let alone = count_unreachable(&git, &repository, topic).await;
    assert_eq!(alone.unwrap(), 0);
    let replayed = Replayed {
        start: topic,
        onto: main,
        head: main,
    };
    let own = count_own_commits(&git, &repository, replayed).await;
    assert_eq!(own.unwrap(), 0);
    let added = RepositoryPath::parse("added.md").unwrap();
    let staged = staged_as_in(&git, &repository, "topic", std::slice::from_ref(&added)).await;
    assert_eq!(staged.unwrap(), [added].into());
    let arrivals = [Arrival::Whole {
        commit: topic.to_string(),
    }];
    let overwritten = find_overwritten_by_first(&git, &repository, &arrivals).await;
    assert_eq!(overwritten.unwrap(), none);
    trap.assert_not_run("looking for local work");
    trap.assert_plain_git_is_caught();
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
    let bases = read_merge_bases(&git, &repository, topic).await.unwrap();
    let touched = read_touched_by_merge(&git, &repository, &bases, topic).await;
    assert!(touched.unwrap().contains("added.md"));
    let commit = |id: CommitId| id.to_string();
    let arrivals = [
        Arrival::Whole {
            commit: commit(topic),
        },
        Arrival::Change {
            from: commit(bases[0]),
            to: commit(topic),
        },
        Arrival::Replay {
            onto: commit(topic),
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
    let source = MergeSource::Branch(AnyBranch::Local { name });
    let message = propose_merge_message(&git, &repository, &source, topic).await;
    assert_eq!(message.unwrap().trim_end(), "Merge branch 'topic'");
    // L'editor del repository lo sceglie chi lo ha scritto: conta solo quello dell'utente.
    let editor = read_editor(&git, &repository).await.unwrap();
    assert!(!editor.is_some_and(|editor| editor.contains("program-was-started")));
    assert!(!trap.marker.exists(), "reading started a program");

    trap.test.git(&["log", "-1", "--patch"]);
    assert!(trap.marker.exists(), "the trap itself does not work");
}
