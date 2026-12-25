//! Prove con il git installato su repository temporanei.

// Anche le funzioni di appoggio fanno parte del test: se falliscono deve fallire.
#![allow(clippy::unwrap_used)]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use talea_core::{ChangeKind, ConflictKind, Head, RepositoryLayout, Upstream, WorkTreeStatus};
use talea_git::{
    Git, GitError, GitInstallation, GitVersion, SearchEnvironment, discover_repository, read_status,
};
use talea_testkit::TestRepository;

async fn installed_git() -> Git {
    let installation = GitInstallation::find(&SearchEnvironment::from_process())
        .await
        .unwrap();
    Git::new(installation)
}

/// Riconosce il repository e ne legge lo stato, come fa l'applicazione.
async fn status_of(folder: &Path) -> Result<WorkTreeStatus, GitError> {
    let git = installed_git().await;
    let repository = discover_repository(&git, folder).await?;
    read_status(&git, &repository).await
}

/// Confronta due percorsi anche quando la cartella temporanea passa da un collegamento.
fn assert_same_folder(actual: &Path, expected: &Path) {
    let resolve = |path: &Path| std::fs::canonicalize(path).unwrap();
    assert_eq!(resolve(actual), resolve(expected));
}

fn write_hook(repository: &TestRepository, name: &str, script: &str) {
    let hook = format!(".git/hooks/{name}");
    repository.write(&hook, &format!("#!/bin/sh\n{script}\n"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let executable = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(repository.work_tree().join(&hook), executable).unwrap();
    }
}

mod installation {
    use super::*;

    #[tokio::test]
    async fn installed_git_is_found_and_recent_enough() {
        let installation = GitInstallation::find(&SearchEnvironment::from_process())
            .await
            .unwrap();
        assert!(installation.version() >= GitVersion::MINIMUM);
    }

    #[tokio::test]
    async fn missing_git_reports_where_it_was_searched() {
        let empty = tempfile::tempdir().unwrap();
        let environment = SearchEnvironment {
            explicit: None,
            path: empty.path().into(),
            known_folders: Vec::new(),
        };
        let error = GitInstallation::find(&environment).await.unwrap_err();
        assert!(matches!(error, GitError::NotFound { searched } if searched.len() == 1));
    }

    /// Un'app grafica può ricevere un PATH senza le cartelle degli strumenti di git.
    #[tokio::test]
    async fn hooks_run_even_with_a_minimal_path() {
        let found = which_git();
        let environment = SearchEnvironment {
            explicit: None,
            path: found.parent().unwrap().into(),
            known_folders: Vec::new(),
        };
        let installation = GitInstallation::find(&environment).await.unwrap();
        let repository = TestRepository::with_commit();
        write_hook(&repository, "pre-commit", "echo hook-was-here >&2; exit 7");

        let output = Command::new(installation.executable())
            .args(["hook", "run", "pre-commit"])
            .current_dir(repository.work_tree())
            .env("PATH", installation.path())
            .output()
            .unwrap();

        let message = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(7), "{message}");
        assert!(message.contains("hook-was-here"), "{message}");
    }

    fn which_git() -> PathBuf {
        let name = if cfg!(windows) { "git.exe" } else { "git" };
        std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|folder| folder.join(name))
            .find(|candidate| candidate.is_file())
            .unwrap()
    }
}

mod discovery {
    use super::*;

    #[tokio::test]
    async fn repository_is_found_from_a_subfolder() {
        let test = TestRepository::with_commit();
        test.write("src/deep/file.txt", "content");

        let repository =
            discover_repository(&installed_git().await, &test.work_tree().join("src/deep"))
                .await
                .unwrap();

        assert_same_folder(repository.root(), test.work_tree());
    }

    #[tokio::test]
    async fn folder_names_can_contain_spaces_accents_and_emoji() {
        for name in ["with space", "però così", "ramo 🌱"] {
            let test = TestRepository::in_folder(name);
            let repository = discover_repository(&installed_git().await, test.work_tree())
                .await
                .unwrap();
            assert_same_folder(repository.root(), test.work_tree());
        }
    }

    #[tokio::test]
    async fn linked_work_trees_share_the_common_folder() {
        let test = TestRepository::with_commit();
        let linked = test.parent().join("linked");
        test.git(&[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "side",
            linked.to_str().unwrap(),
        ]);
        let git = installed_git().await;

        let main = discover_repository(&git, test.work_tree()).await.unwrap();
        let side = discover_repository(&git, &linked).await.unwrap();

        assert_ne!(main.root(), side.root());
        assert_same_folder(main.common_dir(), side.common_dir());
        assert_same_folder(side.root(), &linked);
        let status = read_status(&git, &side).await.unwrap();
        assert!(matches!(status.head, Head::Branch { name, .. } if name == "side"));
    }

    #[tokio::test]
    async fn bare_repository_has_no_work_tree() {
        let test = TestRepository::with_commit();
        let bare = test.parent().join("copy.git");
        test.git(&["clone", "--quiet", "--bare", ".", bare.to_str().unwrap()]);

        let repository = discover_repository(&installed_git().await, &bare)
            .await
            .unwrap();

        assert!(matches!(repository, RepositoryLayout::Bare { .. }));
        assert_same_folder(repository.root(), &bare);
    }

    #[tokio::test]
    async fn ordinary_folder_is_not_a_repository() {
        let folder = tempfile::tempdir().unwrap();
        let error = discover_repository(&installed_git().await, folder.path())
            .await
            .unwrap_err();
        assert!(
            matches!(error, GitError::NotARepository { .. }),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn git_folder_itself_is_not_a_work_tree() {
        let test = TestRepository::with_commit();
        let error = discover_repository(&installed_git().await, &test.work_tree().join(".git"))
            .await
            .unwrap_err();
        assert!(
            matches!(error, GitError::WithoutWorkTree { .. }),
            "{error:?}"
        );
    }
}

mod work_tree_status {
    use super::*;

    #[tokio::test]
    async fn new_repository_is_unborn_and_clean() {
        let test = TestRepository::unborn();
        let status = status_of(test.work_tree()).await.unwrap();

        assert_eq!(
            status.head,
            Head::Unborn {
                name: "main".into()
            }
        );
        assert!(status.staged.is_empty() && status.unstaged.is_empty());
        assert!(status.untracked.is_empty() && status.conflicted.is_empty());
        assert_eq!(status.upstream, None);
    }

    #[tokio::test]
    async fn changes_are_split_between_stage_and_work_tree() {
        let test = TestRepository::with_commit();
        test.write("to delete.txt", "bye");
        test.write(
            "to rename.txt",
            "a long enough content to be recognized as the same file\n",
        );
        test.commit("More files");
        test.write("README.md", "second\n");
        test.git(&["add", "README.md"]);
        test.write("README.md", "third\n");
        test.git(&["rm", "--quiet", "to delete.txt"]);
        test.git(&["mv", "to rename.txt", "rinominato è 🌱.txt"]);
        test.write("nuova cartella/file.txt", "new");

        let status = status_of(test.work_tree()).await.unwrap();

        let staged: Vec<_> = status
            .staged
            .iter()
            .map(|file| (file.path.as_str(), &file.change))
            .collect();
        assert_eq!(
            staged,
            [
                ("README.md", &ChangeKind::Modified),
                (
                    "rinominato è 🌱.txt",
                    &ChangeKind::Renamed {
                        from: "to rename.txt".into()
                    }
                ),
                ("to delete.txt", &ChangeKind::Deleted),
            ]
        );
        assert_eq!(status.unstaged.len(), 1);
        assert_eq!(status.unstaged[0].path, "README.md");
        assert_eq!(status.untracked, ["nuova cartella/file.txt"]);
    }

    #[tokio::test]
    async fn conflicts_of_a_merge_are_listed() {
        let test = TestRepository::with_commit();
        test.git(&["switch", "--quiet", "-c", "side"]);
        test.write("README.md", "theirs\n");
        test.commit("Their change");
        test.git(&["switch", "--quiet", "main"]);
        test.write("README.md", "ours\n");
        test.commit("Our change");
        test.git_expecting_failure(&["merge", "side"]);

        let status = status_of(test.work_tree()).await.unwrap();

        assert_eq!(status.conflicted.len(), 1);
        assert_eq!(status.conflicted[0].path, "README.md");
        assert_eq!(status.conflicted[0].conflict, ConflictKind::BothModified);
    }

    #[tokio::test]
    async fn detached_head_and_stash_are_reported() {
        let test = TestRepository::with_commit();
        let commit = test.git(&["rev-parse", "HEAD"]);
        test.write("README.md", "to stash\n");
        test.git(&["stash", "--quiet"]);
        test.git(&["checkout", "--quiet", "--detach"]);

        let status = status_of(test.work_tree()).await.unwrap();

        assert!(
            matches!(&status.head, Head::Detached { commit: found } if found.as_str() == commit)
        );
        assert_eq!(status.stash_count, 1);
    }

    #[tokio::test]
    async fn distance_from_the_followed_branch_is_reported() {
        let origin = TestRepository::with_commit();
        let clone = origin.parent().join("clone");
        origin.git(&["clone", "--quiet", ".", clone.to_str().unwrap()]);
        origin.write("README.md", "newer\n");
        origin.commit("Ahead of the clone");
        run_git(&clone, &["fetch", "--quiet"]);

        let status = status_of(&clone).await.unwrap();
        assert_eq!(
            status.upstream,
            Some(Upstream::Tracked {
                name: "origin/main".into(),
                ahead: 0,
                behind: 1
            })
        );

        run_git(&clone, &["update-ref", "-d", "refs/remotes/origin/main"]);
        let status = status_of(&clone).await.unwrap();
        assert_eq!(
            status.upstream,
            Some(Upstream::Gone {
                name: "origin/main".into()
            })
        );
    }

    fn run_git(directory: &Path, arguments: &[&str]) {
        let status = Command::new("git")
            .current_dir(directory)
            .args(arguments)
            .status()
            .unwrap();
        assert!(status.success(), "git {arguments:?}");
    }
}

/// Un repository scaricato da altri può chiedere a git di avviare programmi: leggerlo non deve
/// eseguirne nessuno.
mod untrusted_repository {
    use super::*;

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
}

/// Talea può essere avviato da un hook, che riceve `GIT_DIR` e altre variabili simili.
mod inherited_environment {
    use super::*;

    const FOLDER_VARIABLE: &str = "TALEA_TEST_WORK_TREE";

    #[test]
    fn variables_of_another_repository_are_ignored() {
        let current = TestRepository::in_folder("current");
        let other = TestRepository::in_folder("other");

        // Le variabili d'ambiente valgono per tutto il processo: il controllo gira in uno a parte.
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "inherited_environment::current_repository_is_used",
            ])
            .env(FOLDER_VARIABLE, current.work_tree())
            .env("GIT_DIR", other.work_tree().join(".git"))
            .env("GIT_WORK_TREE", other.work_tree())
            .status()
            .unwrap();

        assert!(status.success());
    }

    #[tokio::test]
    #[ignore = "started by variables_of_another_repository_are_ignored"]
    async fn current_repository_is_used() {
        let folder = PathBuf::from(std::env::var_os(FOLDER_VARIABLE).unwrap());
        let repository = discover_repository(&installed_git().await, &folder)
            .await
            .unwrap();
        assert_same_folder(repository.root(), &folder);
    }
}
