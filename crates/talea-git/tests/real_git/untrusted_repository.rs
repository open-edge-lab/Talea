//! Un repository scaricato da altri può chiedere a git di avviare programmi: leggerlo non deve
//! eseguirne nessuno.

use std::fs::File;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use talea_core::{CommitId, FileDifference};
use talea_git::{
    ComparedFile, discover_repository, read_commit, read_commit_difference, read_commit_files,
    read_commit_line_counts, read_commits_changing, read_history, read_references,
    read_staged_difference, read_unstaged_difference,
};
use talea_testkit::TestRepository;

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
        std::fs::write(&script, format!("#!/bin/sh\n{}\n", self.command(then))).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let executable = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(&script, executable).unwrap();
        }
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
    git.read_content(&repository, "diff", ["--patch"])
        .await
        .unwrap();
    assert!(!trap.marker.exists(), "reading started a hook");

    touch_on_day(2);
    trap.test.git(&["diff", "--patch"]);
    assert!(trap.marker.exists(), "the trap itself does not work");
}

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

#[tokio::test]
async fn program_of_a_local_remote_is_not_started() {
    let trap = Trap::new();
    let program = trap.command("exit 1");
    assert_download_is_harmless(
        &trap,
        &[
            ("remote.origin.url", "."),
            ("remote.origin.uploadpack", &program),
        ],
    )
    .await;
}

/// Per l'indirizzo `nome::altro` git avvia `git remote-nome`, che può essere un alias del
/// repository. Permettere un solo protocollo dal nome fisso, qui `none`, non basta.
#[tokio::test]
async fn protocol_invented_by_the_repository_is_not_started() {
    let trap = Trap::new();
    let alias = format!("!{}", trap.command("exit 1"));
    assert_download_is_harmless(
        &trap,
        &[
            ("remote.origin.url", "none::anywhere"),
            ("alias.remote-none", &alias),
        ],
    )
    .await;
}

/// Anche un elenco vuoto di protocolli permessi ne ammette uno: quello senza nome.
#[tokio::test]
async fn protocol_without_a_name_is_not_started() {
    let trap = Trap::new();
    let alias = format!("!{}", trap.command("exit 1"));
    assert_download_is_harmless(
        &trap,
        &[
            ("remote.origin.url", "::anywhere"),
            ("alias.remote-", &alias),
        ],
    )
    .await;
}

/// Un clone parziale scarica da solo gli oggetti mancanti, avviando i programmi indicati
/// nella sua configurazione.
async fn assert_download_is_harmless(trap: &Trap, remote: &[(&str, &str)]) {
    let content = "a line that makes the two files similar enough\n".repeat(20);
    trap.test.write("before.txt", &content);
    trap.test.commit("File to rename");
    let blob = trap.test.git(&["rev-parse", "HEAD:before.txt"]);
    trap.test.git(&["mv", "before.txt", "after.txt"]);
    trap.test.write("after.txt", &format!("{content}changed\n"));
    trap.test.git(&["add", "after.txt"]);
    let objects = trap.test.work_tree().join(".git/objects");
    std::fs::remove_file(objects.join(&blob[..2]).join(&blob[2..])).unwrap();
    let partial_clone = [
        ("core.repositoryFormatVersion", "1"),
        ("extensions.partialClone", "origin"),
        ("remote.origin.promisor", "true"),
    ];
    for (key, value) in partial_clone.iter().chain(remote) {
        trap.test.git(&["config", key, value]);
    }

    // Senza l'oggetto il confronto può fallire: conta solo che nessun programma sia partito.
    let _ = status_of(trap.test.work_tree()).await;
    assert!(
        !trap.marker.exists(),
        "reading the repository started its program"
    );

    trap.test.git_expecting_failure(&["status", "--porcelain"]);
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
    let file = ComparedFile {
        path: "README.md",
        previous_path: None,
    };
    read_commit(&git, &repository, head).await.unwrap();
    read_commit_files(&git, &repository, head).await.unwrap();
    read_commit_line_counts(&git, &repository, head)
        .await
        .unwrap();
    let changing = read_commits_changing(&git, &repository, &[head], file.path).await;
    assert_eq!(changing.unwrap().len(), 2);
    for difference in [
        read_commit_difference(&git, &repository, head, file).await,
        read_staged_difference(&git, &repository, file).await,
        read_unstaged_difference(&git, &repository, file.path).await,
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

#[tokio::test]
async fn submodules_are_not_inspected() {
    let trap = Trap::new();
    trap.test.git(&["clone", "--quiet", ".", "module"]);
    trap.test.commit("Add a submodule");
    trap.test
        .write("module/.gitattributes", "*.md filter=simple\n");
    trap.test.write("module/README.md", SAME_SIZE_AS_COMMITTED);
    trap.test.git(&[
        "-C",
        "module",
        "config",
        "filter.simple.clean",
        &trap.command("cat"),
    ]);

    trap.assert_reading_is_harmless().await;
    trap.assert_plain_git_is_caught();
}
