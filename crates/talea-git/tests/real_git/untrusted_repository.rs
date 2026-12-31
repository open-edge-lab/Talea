//! Un repository scaricato da altri può chiedere a git di avviare programmi: leggerlo non deve
//! eseguirne nessuno.

mod before_changes;
mod changes;
mod conflicts;
mod downloads;
mod filters;
#[cfg(windows)]
mod names;
mod nested;
mod remotes;
mod unseen;
#[cfg(windows)]
mod windows_places;

use std::fs::File;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use talea_core::{CommitId, FileDifference, RepositoryPath};
use talea_git::{
    ComparedFile, discover_repository, read_commit, read_commit_difference, read_commit_files,
    read_commit_line_counts, read_commits_changing, read_history, read_movements, read_references,
    read_staged_difference, read_unstaged_difference,
};
use talea_testkit::{TestRepository, write_script};

use super::{installed_git, status_of, write_hook};

/// Con la stessa dimensione del file registrato git deve confrontare il contenuto, e per farlo
/// avvia i filtri.
const SAME_SIZE_AS_COMMITTED: &str = "fresh\n";

const ONE_DAY: Duration = Duration::from_hours(24);

/// Repository con un comando che, se eseguito, lascia una traccia.
struct Trap {
    test: TestRepository,
    marker: PathBuf,
}

impl Trap {
    fn new() -> Self {
        let test = TestRepository::with_commit();
        let marker = test.parent().join("program-was-started");
        Self { test, marker }
    }

    /// Come [`Self::command`], per le impostazioni che accettano solo il percorso di un programma.
    fn program(&self, then: &str) -> String {
        let script = self.test.parent().join("trap.sh");
        write_script(&script, &self.command(then));
        script.to_string_lossy().replace('\\', "/")
    }

    /// Comando che lascia la traccia e poi si comporta come `then`.
    fn command(&self, then: &str) -> String {
        let marker = self.marker.to_string_lossy().replace('\\', "/");
        format!("sh -c 'echo started > \"{marker}\"; {then}'")
    }

    async fn assert_reading_is_harmless(&self) {
        status_of(self.test.work_tree()).await.unwrap();
        assert!(
            !self.marker.exists(),
            "reading the repository started its program"
        );
    }

    fn assert_not_run(&self, step: &str) {
        assert!(!self.marker.exists(), "{step} started a program");
    }

    /// Conferma che la trappola funziona davvero con un normale `git status`.
    fn assert_plain_git_is_caught(&self) {
        self.test.git(&["status", "--porcelain"]);
        assert!(self.marker.exists(), "the trap itself does not work");
    }
}

#[tokio::test]
async fn fsmonitor_program_is_not_started() {
    let trap = Trap::new();
    trap.test
        .git(&["config", "core.fsmonitor", &trap.command("exit 1")]);

    trap.assert_reading_is_harmless().await;
    trap.assert_plain_git_is_caught();
}

/// `git diff` riscrive da solo l'indice quando un file è stato toccato, e dopo averlo scritto
/// avvia un hook.
#[tokio::test]
async fn hooks_are_not_started() {
    let trap = Trap::new();
    write_hook(&trap.test, "post-index-change", &trap.command("exit 0"));
    let touch_on_day = |day| {
        File::options()
            .write(true)
            .open(trap.test.work_tree().join("README.md"))
            .and_then(|file| file.set_modified(SystemTime::UNIX_EPOCH + day * ONE_DAY))
            .unwrap();
    };

    touch_on_day(1);
    let git = installed_git().await;
    let repository = discover_repository(&git, trap.test.work_tree())
        .await
        .unwrap();
    let reading = git.reading(&repository, "diff", ["--patch"]);
    reading.of_work_files().output().await.unwrap();
    assert!(!trap.marker.exists(), "reading started a hook");

    touch_on_day(2);
    trap.test.git(&["diff", "--patch"]);
    assert!(trap.marker.exists(), "the trap itself does not work");
}

/// Un tipo di file può avere un programma per convertirlo in testo e uno per confrontarlo.
#[tokio::test]
async fn difference_programs_are_not_started() {
    let trap = Trap::new();
    trap.test.write(".gitattributes", "*.md diff=evil\n");
    trap.test.commit("Attributes");
    trap.test.write("README.md", "second\n");
    trap.test.commit("Change");
    trap.test.write("README.md", "staged\n");
    trap.test.git(&["add", "README.md"]);
    trap.test.write("README.md", "unstaged\n");
    let program = trap.command("cat");
    for setting in ["diff.evil.textconv", "diff.evil.command", "diff.external"] {
        trap.test.git(&["config", setting, &program]);
    }

    let git = installed_git().await;
    let repository = discover_repository(&git, trap.test.work_tree())
        .await
        .unwrap();
    let head = CommitId::parse(&trap.test.git(&["rev-parse", "HEAD"])).unwrap();
    let path = RepositoryPath::parse("README.md").unwrap();
    let file = ComparedFile {
        path: &path,
        previous_path: None,
    };
    read_commit(&git, &repository, head).await.unwrap();
    read_commit_files(&git, &repository, head, None)
        .await
        .unwrap();
    read_commit_line_counts(&git, &repository, head, None)
        .await
        .unwrap();
    // Anche fra due commit qualsiasi, come per una richiesta di unione.
    let first = trap.test.git(&["rev-list", "--max-parents=0", "HEAD"]);
    let since = CommitId::parse(&first);
    read_commit_files(&git, &repository, head, since)
        .await
        .unwrap();
    read_commit_line_counts(&git, &repository, head, since)
        .await
        .unwrap();
    let changing = read_commits_changing(&git, &repository, &[head], &path).await;
    assert_eq!(changing.unwrap().len(), 2);
    for difference in [
        read_commit_difference(&git, &repository, head, None, file).await,
        read_commit_difference(&git, &repository, head, since, file).await,
        read_staged_difference(&git, &repository, file).await,
        read_unstaged_difference(&git, &repository, &path).await,
    ] {
        assert!(matches!(difference, Ok(FileDifference::Text { .. })));
    }
    assert!(!trap.marker.exists(), "reading started a program");

    trap.test.git(&["log", "-1", "--patch"]);
    assert!(trap.marker.exists(), "the trap itself does not work");
}

/// `git log` verifica le firme se il repository lo chiede, con il programma indicato da lui.
#[tokio::test]
async fn signatures_are_not_verified() {
    let trap = Trap::new();
    trap.test.git(&["config", "log.showSignature", "true"]);
    trap.test
        .git(&["config", "gpg.program", &trap.program("exit 1")]);
    let unsigned = trap.test.git(&["cat-file", "commit", "HEAD"]);
    let signature = "gpgsig -----BEGIN PGP SIGNATURE-----\n \n iQ==\n -----END PGP SIGNATURE-----";
    let signed = unsigned.replacen("\n\n", &format!("\n{signature}\n\n"), 1);
    trap.test.write("signed", &format!("{signed}\n"));
    let commit = trap
        .test
        .git(&["hash-object", "-t", "commit", "-w", "signed"]);
    trap.test.git(&["reset", "--quiet", "--soft", &commit]);

    let git = installed_git().await;
    let repository = discover_repository(&git, trap.test.work_tree())
        .await
        .unwrap();
    read_references(&git, &repository).await.unwrap();
    let first = CommitId::parse(&trap.test.git(&["rev-parse", "HEAD@{1}"])).unwrap();
    let movements = read_movements(&git, &repository, first).await.unwrap();
    assert_eq!(movements.unwrap().len(), 1);
    let tip = CommitId::parse(&commit).unwrap();
    let mut read = 0;
    read_history(&git, &repository, &[tip], &[], |commits| {
        read += commits.len();
    })
    .await
    .unwrap();
    assert_eq!(read, 1);
    assert!(!trap.marker.exists(), "reading started a program");

    trap.test.git(&["log", "-1"]);
    assert!(trap.marker.exists(), "the trap itself does not work");
}

/// Un submodule ha una configurazione sua, con i propri filtri. Questo è anche a un commit diverso da
/// quello registrato.
fn trap_in_a_submodule() -> Trap {
    let trap = Trap::new();
    let in_module = |arguments: &[&str]| {
        let identity = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
        let module = ["-C", "module"].iter().chain(&identity);
        let command: Vec<_> = module.chain(arguments).copied().collect();
        trap.test.git(&command);
    };
    trap.test.git(&["clone", "--quiet", ".", "module"]);
    trap.test.commit("Add a submodule");
    in_module(&["commit", "--quiet", "--allow-empty", "--message", "Next"]);
    in_module(&["config", "filter.simple.clean", &trap.command("cat")]);
    trap.test
        .write("module/.gitattributes", "*.md filter=simple\n");
    trap.test.write("module/README.md", SAME_SIZE_AS_COMMITTED);
    trap
}

#[tokio::test]
async fn submodules_are_not_inspected() {
    let trap = trap_in_a_submodule();
    trap.assert_reading_is_harmless().await;
    trap.assert_plain_git_is_caught();
}

/// Neppure quando l'utente si fida del repository che lo contiene: la domanda non ne parlava.
#[tokio::test]
async fn difference_of_a_submodule_does_not_enter_it() {
    let trap = trap_in_a_submodule();
    let git = installed_git().await;
    let repository = discover_repository(&git, trap.test.work_tree())
        .await
        .unwrap();
    let module = RepositoryPath::parse("module").unwrap();

    for git in [git.running_filters(), git] {
        let difference = read_unstaged_difference(&git, &repository, &module).await;
        assert!(matches!(difference, Ok(FileDifference::Text { .. })));
    }
    assert!(!trap.marker.exists(), "reading entered the submodule");

    trap.assert_plain_git_is_caught();
}
