//! Modifiche: partono solo i programmi che l'utente ha visto. Questi non comparirebbero fra quelli.

use talea_core::{ChosenFiles, CommitId, ReferenceName, RepositoryLayout, RepositoryPath};
use talea_git::{
    ChangingGit, Destination, Git, GitInstallation, Purpose, Rewrite, SavedFiles,
    SearchEnvironment, discover_repository, rebase, switch,
};
use talea_testkit::TestRepository;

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

pub fn chosen(names: &[&str]) -> ChosenFiles {
    let paths = names
        .iter()
        .map(|name| RepositoryPath::parse(*name).unwrap());
    ChosenFiles::try_from(paths.collect::<Vec<_>>()).unwrap()
}

pub fn commit(test: &TestRepository, name: &str) -> CommitId {
    CommitId::parse(&test.git(&["rev-parse", name])).unwrap()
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
