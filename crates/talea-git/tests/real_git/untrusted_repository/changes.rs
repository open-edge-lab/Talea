//! Modifiche: partono solo i programmi che l'utente ha visto. Questi non comparirebbero fra quelli.

use talea_core::{
    ChosenFiles, CommitId, CommitMessage, ReferenceName, RepositoryLayout, RepositoryPath,
};
use talea_git::{
    ChangingGit, Destination, Git, GitInstallation, Pick, Purpose, Rewrite, SavedFiles,
    SearchEnvironment, StagedFiles, StashContent, apply_stash, clear_files, create_commit,
    create_stash, discover_repository, merge, pick, read_head, rebase, reset_branch,
    restore_from_stage, stage_files, switch, unstage_files,
};
use talea_testkit::TestRepository;
use tokio_util::sync::CancellationToken;

use super::Trap;

pub async fn changing(test: &TestRepository) -> (ChangingGit, RepositoryLayout) {
    let search = SearchEnvironment {
        variables: test.variables(),
        ..SearchEnvironment::from_process()
    };
    let git = Git::new(GitInstallation::find(&search).await.unwrap());
    let layout = discover_repository(&git, test.work_tree()).await.unwrap();
    (git.for_changes(), layout)
}

fn chosen(names: &[&str]) -> ChosenFiles {
    let paths = names
        .iter()
        .map(|name| RepositoryPath::parse(*name).unwrap());
    ChosenFiles::try_from(paths.collect::<Vec<_>>()).unwrap()
}

fn commit(test: &TestRepository, name: &str) -> CommitId {
    CommitId::parse(&test.git(&["rev-parse", name])).unwrap()
}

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
    let (git, layout) = changing(test).await;
    let (git, layout) = (&git, &layout);
    let harmless = |step: &str| {
        assert!(!trap.marker.exists(), "{step} started a program");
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
    let content = StashContent {
        head: read_head(git.reader(), layout).await.unwrap(),
        staged: StagedFiles::default(),
        tracked: vec![RepositoryPath::parse("README.md").unwrap()],
        new: vec![RepositoryPath::parse("new.txt").unwrap()],
    };
    let stash = create_stash(git, layout, &content, None).await.unwrap();
    harmless("stash");
    clear_files(git, layout, &all).await.unwrap();
    harmless("clear");
    assert_eq!(
        apply_stash(git, layout, stash).await.unwrap(),
        Rewrite::Done
    );
    harmless("apply");
    clear_files(git, layout, &all).await.unwrap();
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
    let branch = talea_core::AnyBranch::Local { name: name.clone() };
    merge(git, layout, &branch, topic, "Merge").await.unwrap();
    harmless("merge");
    switch(git, layout, back).await.unwrap();
    rebase(git, layout, topic).await.unwrap();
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
    let (git, layout) = changing(test).await;
    stage_files(&git, &layout, &chosen(&["nested"]))
        .await
        .unwrap();
    let name = ReferenceName::parse("topic").unwrap();
    let branch = talea_core::AnyBranch::Local { name };
    let topic = commit(test, "topic");
    let outcome = merge(&git, &layout, &branch, topic, "Merge").await.unwrap();
    assert!(matches!(outcome, Rewrite::Blocked { .. }), "{outcome:?}");
    assert!(!trap.marker.exists());
    assert_eq!(test.git(&["log", "-1", "--format=%s"]), "Main");
}

/// Un a capo nel modo di scrivere i titoli aggiungerebbe un passo a un rebase.
#[tokio::test]
async fn titles_of_a_rebase_are_not_commands() {
    let trap = Trap::new();
    let test = &trap.test;
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("topic.txt", "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("main.txt", "main\n");
    test.commit("Main");
    let format = format!("%s%nexec {}", trap.command("exit 0"));
    test.git(&["config", "rebase.instructionFormat", &format]);
    let (git, layout) = changing(test).await;
    let topic = commit(test, "topic");
    assert_eq!(rebase(&git, &layout, topic).await.unwrap(), Rewrite::Done);
    assert!(!trap.marker.exists(), "a title became a command");
    test.git(&["reset", "--quiet", "--hard", "ORIG_HEAD"]);
    test.git(&["rebase", "--quiet", "topic"]);
    assert!(trap.marker.exists(), "the trap itself does not work");
}

/// In un clone parziale git scarica ciò che manca, anche con un comando scelto dal repository.
#[tokio::test]
async fn missing_objects_are_not_asked_to_a_program() {
    for url in ["ext::sh", "anything::x"] {
        let trap = Trap::new();
        let test = &trap.test;
        test.git(&["switch", "--quiet", "--create", "topic"]);
        test.write("missing.txt", "missing\n");
        test.commit("Topic");
        let blob = test.git(&["rev-parse", "topic:missing.txt"]);
        test.git(&["switch", "--quiet", "main"]);
        let objects = test.work_tree().join(".git/objects");
        std::fs::remove_file(objects.join(&blob[..2]).join(&blob[2..])).unwrap();
        let alias = format!("!{}", trap.command("exit 1"));
        let ext = format!("ext::{}", trap.program("exit 1"));
        for (key, value) in [
            ("core.repositoryFormatVersion", "1"),
            ("extensions.partialClone", "origin"),
            ("remote.origin.promisor", "true"),
            ("protocol.ext.allow", "always"),
            ("alias.remote-anything", &alias),
            (
                "remote.origin.url",
                if url == "ext::sh" { &ext } else { url },
            ),
        ] {
            test.git(&["config", key, value]);
        }
        let (git, layout) = changing(test).await;
        let name = ReferenceName::parse("topic").unwrap();
        // Senza l'oggetto non si può passare: conta che nessun programma sia partito.
        let _ = switch(&git, &layout, Destination::Branch(&name)).await;
        assert!(!trap.marker.exists(), "{url}");
        // Anche dal terminale può riuscire o no, secondo la versione.
        let _ = std::process::Command::new("git")
            .args(["switch", "--quiet", "topic"])
            .current_dir(test.work_tree())
            .envs(test.variables())
            .output()
            .unwrap();
        assert!(trap.marker.exists(), "{url}: the trap itself does not work");
    }
}

/// Il repository può chiedere di mostrare un oggetto al posto di un altro: tornando indietro un file avrebbe
/// un contenuto scelto da lui.
#[tokio::test]
async fn saved_files_come_back_as_they_were() {
    let test = TestRepository::with_commit();
    test.write("README.md", "mine\n");
    let real = test.git(&["hash-object", "-w", "README.md"]);
    let fake = test.git_reading(&["hash-object", "-w", "--stdin"], "chosen by the author\n");
    test.git(&["update-ref", &format!("refs/replace/{real}"), &fake]);
    let (git, layout) = changing(&test).await;
    let files = chosen(&["README.md"]);
    let saved = SavedFiles::read(&git, &layout, &files, Purpose::Keep);
    let saved = saved.await.unwrap();
    test.write("README.md", "something else\n");
    saved.restore(&git, &layout).await.unwrap();
    assert_eq!(test.read("README.md").unwrap(), b"mine\n");
}
