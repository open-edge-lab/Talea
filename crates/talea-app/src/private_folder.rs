//! Creazione di cartelle che solo l'utente corrente può leggere.

use std::io;
use std::path::Path;

/// Crea la cartella, o corregge i permessi di una già esistente.
#[cfg(unix)]
pub fn create(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    // `mode` vale solo per le cartelle appena create.
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))
}

/// Crea la cartella, o corregge i permessi di una già esistente.
///
/// Fuori dalla cartella personale Windows concede di norma l'accesso a tutti gli utenti del PC.
/// I permessi si cambiano con gli strumenti di sistema, per non dover usare codice `unsafe`.
#[cfg(windows)]
pub fn create(folder: &Path) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let user = windows::current_user_id()?;
    windows::set_only_reader(folder, &user)
}

#[cfg(windows)]
mod windows {
    use std::ffi::OsStr;
    use std::io;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Identificatore dell'utente di sistema, che deve poter leggere tutto (antivirus, backup).
    const SYSTEM_ID: &str = "S-1-5-18";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// Identificatore stabile dell'utente corrente, per esempio `S-1-5-21-…-1001`.
    pub fn current_user_id() -> io::Result<String> {
        let output = run_system_tool("whoami.exe", ["/user", "/fo", "csv", "/nh"])?;
        // Una riga come `"pc\nome","S-1-5-21-…"`.
        let id = output
            .trim()
            .rsplit(',')
            .next()
            .map(|id| id.trim_matches('"'));
        id.filter(|id| id.starts_with("S-1-"))
            .map(str::to_owned)
            .ok_or_else(|| io::Error::other("the current user could not be identified"))
    }

    /// Se un altro utente avesse preparato la cartella in anticipo, resterebbe suo proprietario e
    /// potrebbe riaprirsela: oltre ai permessi si cambia quindi il proprietario, contenuto
    /// compreso. Se il sistema lo rifiuta la cartella non va usata.
    pub fn set_only_reader(folder: &Path, user: &str) -> io::Result<()> {
        let icacls = |options: &[&str]| {
            let options = options.iter().map(OsStr::new).chain([OsStr::new("/q")]);
            run_system_tool(
                "icacls.exe",
                [folder.as_os_str()].into_iter().chain(options),
            )
        };
        let grants = [user, SYSTEM_ID].map(|id| format!("*{id}:(OI)(CI)F"));
        icacls(&["/reset", "/t"])?;
        icacls(&["/inheritance:r", "/grant:r", &grants[0], &grants[1]])?;
        icacls(&["/setowner", &format!("*{user}"), "/t"])?;
        Ok(())
    }

    /// Avvia uno strumento dalla cartella di sistema: cercarlo nel PATH potrebbe trovarne un altro.
    fn run_system_tool<A: AsRef<OsStr>>(
        name: &str,
        arguments: impl IntoIterator<Item = A>,
    ) -> io::Result<String> {
        let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let output = Command::new(PathBuf::from(windows).join("System32").join(name))
            .args(arguments)
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(io::Error::other(format!(
                "{name} failed with {}",
                output.status
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::create;

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_enter() {
        use std::os::unix::fs::PermissionsExt;

        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("private");
        std::fs::create_dir(&folder).unwrap();
        create(&folder).unwrap();

        assert_eq!(
            std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    #[cfg(windows)]
    #[test]
    fn only_the_user_and_the_system_can_enter() {
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("private");
        create(&folder).unwrap();

        let output = std::process::Command::new("icacls")
            .arg(&folder)
            .output()
            .unwrap();
        let permissions = String::from_utf8_lossy(&output.stdout).into_owned();

        assert_eq!(permissions.matches("(F)").count(), 2, "{permissions}");
        assert!(
            !permissions.contains("(I)"),
            "inherited permissions remain: {permissions}"
        );
        std::fs::write(folder.join("file"), "still writable").unwrap();
    }
}
