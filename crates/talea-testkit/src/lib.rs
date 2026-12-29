//! Repository temporanei creati con il `git` vero, per i test degli altri crate.

// Crate usato solo dai test: un'operazione di preparazione che fallisce deve fermarli subito.
#![allow(clippy::expect_used, clippy::panic, clippy::missing_panics_doc)]

mod git_server;
mod hosting;
mod http;

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

use tempfile::TempDir;

pub use self::git_server::{GitServer, Mischief};
pub use self::hosting::{
    HostingKind, HostingMischief, HostingServer, TestCheck, TestObstacle, TestOpinion, TestRequest,
};

/// Configurazione globale di git durante le prove, al posto di quella del PC.
const GLOBAL_CONFIG: &str = "[user]
\tname = Test User
\temail = test@example.com
[core]
\tautocrlf = false
[commit]
\tgpgsign = false
";

struct InstalledGit {
    program: PathBuf,
    path: OsString,
}

/// Su Windows il `git` che si trova nel PATH di solito è un avviatore, che raddoppia il tempo di ogni
/// comando: le prove ne eseguono migliaia, e chiamano direttamente quello vero.
fn installed_git() -> &'static InstalledGit {
    static GIT: OnceLock<InstalledGit> = OnceLock::new();
    GIT.get_or_init(|| {
        let path = env::var_os("PATH").unwrap_or_default();
        let found = Command::new("git").arg("--exec-path").output();
        let found = found.expect("git must be installed").stdout;
        let commands = PathBuf::from(String::from_utf8_lossy(&found).trim_end());
        let platform = commands.ancestors().nth(2).unwrap_or(&commands);
        let program = platform.join("bin").join("git.exe");
        if !program.is_file() {
            let program = PathBuf::from("git");
            return InstalledGit { program, path };
        }
        // L'avviatore prepara anche il PATH, dove git cerca `sh` per gli hook.
        let tools = platform.with_file_name("usr").join("bin");
        let folders = [platform.join("bin"), tools].into_iter();
        let path = env::join_paths(folders.chain(env::split_paths(&path)));
        let path = path.expect("folders without separators");
        InstalledGit { program, path }
    })
}

/// Comando di git in una cartella, senza la configurazione del PC. Chi chiama aggiunge gli argomenti.
fn isolated_git(folder: &Path) -> Command {
    let InstalledGit { program, path } = installed_git();
    let mut command = Command::new(program);
    command
        .current_dir(folder)
        .env("PATH", path)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", folder.join("no.gitconfig"));
    command
}

/// Scrive uno script che git può avviare, anche su Unix.
pub fn write_script(path: &Path, commands: &str) {
    let folder = path.parent().expect("folder of the script");
    fs::create_dir_all(folder).expect("folder of the script");
    fs::write(path, format!("#!/bin/sh\n{commands}\n")).expect("test script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let executable = fs::Permissions::from_mode(0o755);
        fs::set_permissions(path, executable).expect("executable script");
    }
}

/// Mette in `link` un collegamento alla cartella `target`.
#[cfg(unix)]
pub fn link_folder(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).expect("link to a folder");
}

/// Mette in `link` una giunzione verso la cartella `target`: a differenza dei collegamenti non richiede
/// permessi speciali.
#[cfg(windows)]
pub fn link_folder(target: &Path, link: &Path) {
    // Per l'interprete dei comandi una `/` dentro un percorso è un'opzione.
    let plain = |path: &Path| path.components().collect::<PathBuf>();
    let made = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([plain(link), plain(target)])
        .output()
        .expect("command interpreter");
    assert!(made.status.success(), "{} was not created", link.display());
}

fn copy_folder(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).expect("readable folder") {
        let entry = entry.expect("entry of the folder");
        let (place, kind) = (to.join(entry.file_name()), entry.file_type().expect("kind"));
        if kind.is_dir() {
            fs::create_dir_all(&place).expect("copied folder");
            copy_folder(&entry.path(), &place);
        } else {
            copy_file(&entry.path(), &place).expect("copied file");
        }
    }
}

#[cfg(windows)]
fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    fs::copy(from, to).map(drop)
}

/// Pezzo per pezzo: in WSL il sistema non riesce a copiare da sé un file che più prove leggono insieme.
#[cfg(unix)]
fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    fs::write(to, fs::read(from)?)?;
    fs::set_permissions(to, fs::metadata(from)?.permissions())
}

/// Repository in una cartella temporanea, eliminata alla fine del test.
#[derive(Debug)]
pub struct TestRepository {
    folder: TempDir,
    work_tree: PathBuf,
}

impl TestRepository {
    /// Repository appena inizializzato sul branch `main`, senza commit.
    pub fn unborn() -> Self {
        Self::in_folder("repository")
    }

    /// Come [`Self::unborn`], con i riferimenti in tabelle (`reftable`) dove git lo sa fare. Le versioni
    /// meno recenti ignorano la richiesta.
    pub fn unborn_with_tables() -> Self {
        let repository = Self::unborn();
        fs::remove_dir_all(repository.work_tree.join(".git")).expect("git folder");
        let status = repository
            .command(&["init", "--quiet", "--initial-branch=main", "--template="])
            .env("GIT_DEFAULT_REF_FORMAT", "reftable")
            .status()
            .expect("git must be installed");
        assert!(status.success(), "git init failed");
        repository
    }

    /// Come [`Self::unborn`], con il nome della cartella scelto dal test.
    pub fn in_folder(name: &str) -> Self {
        let folder = tempfile::tempdir().expect("temporary folder");
        let work_tree = folder.path().join(name);
        fs::create_dir(&work_tree).expect("work tree folder");
        fs::write(folder.path().join("global.gitconfig"), GLOBAL_CONFIG).expect("global config");
        let repository = Self { folder, work_tree };
        // Senza gli hook di esempio, che git copierebbe uno per uno a ogni test.
        repository.git(&["init", "--quiet", "--initial-branch=main", "--template="]);
        repository
    }

    /// Repository con un file `README.md` in un primo commit.
    pub fn with_commit() -> Self {
        let repository = Self::unborn();
        repository.write("README.md", "first\n");
        repository.commit("First commit");
        repository
    }

    /// Copia di tutta la cartella temporanea, con ciò che sta accanto al repository. Costa molto meno che rifarlo.
    #[must_use]
    pub fn duplicate(&self) -> Self {
        let folder = tempfile::tempdir().expect("temporary folder");
        copy_folder(self.folder.path(), folder.path());
        let name = self.work_tree.file_name().expect("name of the work tree");
        let work_tree = folder.path().join(name);
        Self { folder, work_tree }
    }

    pub fn work_tree(&self) -> &Path {
        &self.work_tree
    }

    /// Cartella temporanea che contiene il repository, utile per crearne altri accanto.
    pub fn parent(&self) -> &Path {
        self.folder.path()
    }

    pub fn write(&self, path: &str, content: &str) {
        let file = self.work_tree.join(path);
        let folder = file.parent().expect("file inside the work tree");
        fs::create_dir_all(folder).expect("folder of the file");
        fs::write(file, content).expect("test file");
    }

    /// Registra tutte le modifiche, comprese quelle ai file nuovi.
    pub fn commit(&self, message: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--message", message]);
    }

    /// Come [`Self::commit`], con una data scelta: secondi dal 1970.
    pub fn commit_at(&self, message: &str, seconds: i64) {
        self.git(&["add", "--all"]);
        let date = format!("@{seconds} +0000");
        let status = self
            .command(&["commit", "--quiet", "--message", message])
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date)
            .status()
            .expect("git must be installed");
        assert!(status.success(), "the commit {message:?} failed");
    }

    /// Aspetta che un programma avviato da git crei un file accanto alla cartella di lavoro.
    pub async fn wait_for(&self, name: &str) {
        let file = self.parent().join(name);
        for _ in 0..600 {
            if file.exists() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{} never appeared", file.display());
    }

    /// Contenuto di un file di lavoro, o `None` se manca.
    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        fs::read(self.work_tree.join(path)).ok()
    }

    /// Esegue git e ne restituisce l'output senza spazi finali.
    pub fn git(&self, arguments: &[&str]) -> String {
        let output = self
            .command(arguments)
            .output()
            .expect("git must be installed");
        assert!(
            output.status.success(),
            "git {arguments:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_owned()
    }

    /// Come [`Self::git`], per i comandi che ricevono dei dati.
    pub fn git_reading(&self, arguments: &[&str], input: &str) -> String {
        let file = self.parent().join("input");
        fs::write(&file, input).expect("input file");
        let output = self
            .command(arguments)
            .stdin(fs::File::open(file).expect("input file"))
            .output()
            .expect("git must be installed");
        assert!(output.status.success(), "git {arguments:?} failed");
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_owned()
    }

    /// Esegue un comando di git che deve fallire, per esempio un merge con conflitti.
    pub fn git_expecting_failure(&self, arguments: &[&str]) {
        let output = self
            .command(arguments)
            .output()
            .expect("git must be installed");
        assert!(
            !output.status.success(),
            "git {arguments:?} was expected to fail"
        );
    }

    /// Variabili che isolano git dalla configurazione del PC e gli danno un'identità fittizia.
    ///
    /// Vanno date anche al codice sotto prova, se modifica il repository.
    pub fn variables(&self) -> Vec<(&'static str, OsString)> {
        vec![
            ("GIT_CONFIG_NOSYSTEM", "1".into()),
            ("GIT_CONFIG_GLOBAL", self.global_config().into()),
        ]
    }

    pub fn global_config(&self) -> PathBuf {
        self.folder.path().join("global.gitconfig")
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let InstalledGit { program, path } = installed_git();
        let mut command = Command::new(program);
        command
            .current_dir(&self.work_tree)
            .env("PATH", path)
            .envs(self.variables())
            .args(arguments);
        command
    }
}
