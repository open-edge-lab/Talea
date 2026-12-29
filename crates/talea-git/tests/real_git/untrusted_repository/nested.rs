//! Repository dentro il repository: hanno una configurazione loro, che nessuno ha visto.

use talea_core::{
    AnyBranch, ChosenFiles, CommitMessage, PausedOperation, ReferenceName, RepositoryPath,
};
use talea_git::{
    Clearing, Destination, Pick, Replaying, Rewrite, StagedFiles, Stamps, StashContent, StashRules,
    Step, apply_stash, clear_files, create_commit, create_stash, foresee_merge, merge, pick,
    read_head, read_status, rebase, reset_branch, restore_from_stage, resume, stage_files, switch,
    unstage_files,
};
use talea_testkit::TestRepository;
use tokio_util::sync::CancellationToken;

use super::super::{changing_git, head_of};
use super::Trap;
use super::changes::{chosen, commit};

/// `topic` e `main` hanno un commit ciascuno. Dentro c'è un altro repository, con tutti i programmi che la
/// sua configurazione può indicare, e una modifica che li farebbe partire.
fn with_nested_repository() -> Trap {
    let trap = Trap::new();
    let test = &trap.test;
    let nested = |arguments: &[&str]| {
        let identity = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
        let start = ["-C", "nested"].iter().chain(&identity);
        test.git(&start.chain(arguments).copied().collect::<Vec<_>>());
    };
    test.git(&["init", "--quiet", "--template=", "nested"]);
    test.write("nested/inside.txt", "inside\n");
    nested(&["add", "inside.txt"]);
    nested(&["commit", "--quiet", "--message", "Inside"]);
    test.commit("With another repository");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("topic.txt", "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("main.txt", "main\n");
    test.commit("Main");
    nested(&["config", "core.fsmonitor", &trap.command("exit 1")]);
    nested(&["config", "filter.evil.clean", &trap.command("cat")]);
    test.write("nested/.git/info/attributes", "* filter=evil\n");
    test.write("nested/inside.txt", "INSIDE\n");
    // Ogni submodule può chiedere di essere guardato comunque.
    let modules = "[submodule \"named\"]\n\tpath = nested\n\turl = ./nested\n\tignore = none\n";
    test.write(".gitmodules", modules);
    trap
}

#[tokio::test]
async fn programs_of_a_nested_repository_are_not_started() {
    let trap = with_nested_repository();
    let test = &trap.test;
    let (git, layout) = changing_git(test).await;
    let (git, layout) = (&git, &layout);
    let harmless = |step: &str| {
        assert!(!trap.marker.exists(), "{step} started a program");
    };
    let clear = async |files: &ChosenFiles| {
        let seen = Stamps::of(layout, files.iter());
        let cleared = clear_files(git, layout, files, &seen, Clearing::AllOrNone);
        cleared.await.unwrap();
    };
    let topic = commit(test, "topic");
    let main = commit(test, "main");
    let name = ReferenceName::parse("topic").unwrap();
    let own = ReferenceName::parse("main").unwrap();
    let back = Destination::Moved {
        name: &own,
        commit: main,
    };

    test.write("README.md", "changed\n");
    test.write("new.txt", "new\n");
    let all = chosen(&["README.md", "new.txt", "nested"]);
    stage_files(git, layout, &all).await.unwrap();
    harmless("stage");
    unstage_files(git, layout, &all).await.unwrap();
    harmless("unstage");
    // Con qualcosa in stage si riparte dal commit, altrimenti dallo stage che c'è.
    for staged in [Some(StagedFiles::default()), None] {
        let content = StashContent {
            head: read_head(git.reader(), layout).await.unwrap(),
            staged,
            tracked: vec![RepositoryPath::parse("README.md").unwrap()],
            new: vec![RepositoryPath::parse("new.txt").unwrap()],
        };
        let stash = create_stash(git, layout, &content, None).await.unwrap();
        harmless("stash");
        clear(&all).await;
        harmless("clear");
        let rules = StashRules::read(git, layout, stash).await.unwrap();
        let reapplied = apply_stash(git, layout, &rules).await.unwrap();
        assert_eq!(reapplied.rewrite, Rewrite::Done);
        harmless("apply");
        unstage_files(git, layout, &all).await.unwrap();
    }
    clear(&all).await;
    restore_from_stage(git, layout, &chosen(&["README.md"]))
        .await
        .unwrap();
    harmless("restore");
    switch(git, layout, Destination::Branch(&name))
        .await
        .unwrap();
    harmless("switch");
    switch(git, layout, Destination::Branch(&own))
        .await
        .unwrap();
    let branch = AnyBranch::Local { name: name.clone() };
    let foreseen = foresee_merge(git, layout, &head_of(test), &branch, topic)
        .await
        .unwrap();
    harmless("foresee");
    let merging = merge(git, layout, &branch, topic, "Merge", &foreseen);
    assert_eq!(merging.await.unwrap(), Rewrite::Done);
    harmless("merge");
    switch(git, layout, back).await.unwrap();
    rebase(git, layout, topic, Replaying::default())
        .await
        .unwrap();
    harmless("rebase");
    switch(git, layout, back).await.unwrap();
    pick(git, layout, topic, false, Pick::Copy).await.unwrap();
    harmless("copy");
    // Un commit che non cambia nulla: git ne spiega il motivo mostrando lo stato della cartella.
    let again = pick(git, layout, topic, false, Pick::Copy).await.unwrap();
    assert_eq!(again, Rewrite::Nothing);
    harmless("empty copy");
    pick(git, layout, topic, false, Pick::Opposite)
        .await
        .unwrap();
    harmless("revert");
    let again = pick(git, layout, topic, false, Pick::Opposite)
        .await
        .unwrap();
    assert_eq!(again, Rewrite::Nothing);
    harmless("empty revert");
    reset_branch(git, layout, main).await.unwrap();
    harmless("reset");
    let message = CommitMessage::parse("Empty").unwrap();
    let never = CancellationToken::new();
    create_commit(git, layout, &message, &never).await.unwrap();
    harmless("commit");

    assert_eq!(test.read("nested/inside.txt").unwrap(), b"INSIDE\n");
    test.git(&["status", "--porcelain"]);
    assert!(trap.marker.exists(), "the trap itself does not work");
}

/// Il commit a cui si trova un repository annidato è una modifica come le altre: se è in stage, un'unione non
/// può prenderla con sé.
#[tokio::test]
async fn a_staged_nested_repository_does_not_enter_a_merge() {
    let trap = with_nested_repository();
    let test = &trap.test;
    let identity = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
    let commit_inside = ["commit", "--quiet", "--allow-empty", "-m", "Later"];
    let inside = ["-C", "nested", "-c", "core.fsmonitor=false"].iter();
    test.git(
        &inside
            .chain(&identity)
            .chain(&commit_inside)
            .copied()
            .collect::<Vec<_>>(),
    );
    let _ = std::fs::remove_file(&trap.marker);
    let (git, layout) = changing_git(test).await;
    stage_files(&git, &layout, &chosen(&["nested"]))
        .await
        .unwrap();
    let name = ReferenceName::parse("topic").unwrap();
    let branch = AnyBranch::Local { name };
    let topic = commit(test, "topic");
    let foreseen = foresee_merge(&git, &layout, &head_of(test), &branch, topic)
        .await
        .unwrap();
    let merging = merge(&git, &layout, &branch, topic, "Merge", &foreseen);
    let outcome = merging.await.unwrap();
    assert!(matches!(outcome, Rewrite::Blocked { .. }), "{outcome:?}");
    assert!(!trap.marker.exists());
    assert_eq!(test.git(&["log", "-1", "--format=%s"]), "Main");
}

fn forget_modules_on_disk(test: &TestRepository) {
    std::fs::remove_file(test.work_tree().join(".gitmodules")).unwrap();
}

/// `.gitmodules` può mancare dalla cartella e dallo stage: git usa allora quello dell'ultimo commit. Le
/// versioni recenti guardano la cartella prima ancora di rifiutare un'unione.
#[tokio::test]
async fn modules_known_only_to_the_last_commit_are_ignored_too() {
    let trap = with_nested_repository();
    let test = &trap.test;
    test.git(&["add", ".gitmodules"]);
    test.git(&["commit", "--quiet", "--message", "Modules"]);
    test.git(&["rm", "--quiet", "--cached", ".gitmodules"]);
    forget_modules_on_disk(test);
    let _ = std::fs::remove_file(&trap.marker);
    let (git, layout) = changing_git(test).await;
    let name = ReferenceName::parse("topic").unwrap();
    let branch = AnyBranch::Local { name };
    let topic = commit(test, "topic");
    let foreseen = foresee_merge(&git, &layout, &head_of(test), &branch, topic)
        .await
        .unwrap();
    let merging = merge(&git, &layout, &branch, topic, "Merge", &foreseen);
    let outcome = merging.await.unwrap();
    assert!(matches!(outcome, Rewrite::Blocked { .. }), "{outcome:?}");
    assert!(!trap.marker.exists(), "a merge started a program");
}

/// Una serie di copie in pausa: il secondo commit porta `.gitmodules`, il terzo non cambia nulla e git ne
/// spiega il motivo mostrando lo stato della cartella.
#[tokio::test]
async fn modules_brought_by_a_later_commit_are_ignored_too() {
    let trap = with_nested_repository();
    let test = &trap.test;
    let modules = String::from_utf8(test.read(".gitmodules").unwrap()).unwrap();
    forget_modules_on_disk(test);
    let quiet = |arguments: &[&str]| {
        let start = ["-c", "diff.ignoreSubmodules=all"].iter();
        test.git(&start.chain(arguments).copied().collect::<Vec<_>>());
    };
    let commit_file = |name: &str, content: &str| {
        test.write(name, content);
        quiet(&["add", name]);
        quiet(&["commit", "--quiet", "--message", name]);
    };
    quiet(&["switch", "--quiet", "topic"]);
    commit_file("main.txt", "another content\n");
    commit_file(".gitmodules", &modules);
    commit_file("README.md", "the same on both sides\n");
    quiet(&["switch", "--quiet", "main"]);
    commit_file("README.md", "the same on both sides\n");
    test.git_expecting_failure(&[
        "-c",
        "diff.ignoreSubmodules=all",
        "cherry-pick",
        "topic~3..topic",
    ]);
    test.write("main.txt", "both\n");
    quiet(&["add", "main.txt"]);
    let _ = std::fs::remove_file(&trap.marker);

    let (git, layout) = changing_git(test).await;
    let status = read_status(git.reader(), &layout).await.unwrap();
    let paused = status.paused.unwrap();
    assert!(
        matches!(paused, PausedOperation::CherryPick { remaining: 2, .. }),
        "{paused:?}"
    );
    let never = CancellationToken::new();
    let outcome = resume(&git, &layout, &paused, Step::Continue, &never).await;
    assert_eq!(outcome.unwrap(), Rewrite::Nothing);
    assert!(!trap.marker.exists(), "the series started a program");
    assert!(test.read(".gitmodules").is_some());
}
