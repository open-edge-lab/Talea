//! Con che cosa git si fa riconoscere da un server.

use std::env;
use std::ffi::OsString;
use std::path::Path;

use talea_core::{RepositoryLayout, SecretText};

use crate::error::GitError;
use crate::runner::{ChangingGit, Git};
use crate::settings::{Setting, read_settings, split};

/// Vero se git ha un portachiavi, dove conserva gli account che hanno funzionato.
pub async fn has_keychain(git: &Git, repository: &RepositoryLayout) -> Result<bool, GitError> {
    Ok(has_helper(&read_settings(git, repository).await?))
}

fn has_helper(settings: &[Setting]) -> bool {
    let last = settings.iter().rfind(|setting| {
        let (section, _, name) = split(&setting.key);
        (section, name) == ("credential", "helper")
    });
    // Uno vuoto cancella quelli scritti prima.
    last.is_some_and(|last| !last.value.is_empty())
}

/// Toglie dal portachiavi un account che l'utente non vuole conservare: git lo ha appena aggiunto.
pub async fn forget_account(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    address: &str,
    user: &str,
    password: &SecretText,
) -> Result<(), GitError> {
    let password = password.reveal();
    let has_lines = |text: &str| text.contains(['\n', '\r', '\0']);
    if [address, user, password].into_iter().any(has_lines) {
        // Git leggerebbe altro: ma allora non lo ha nemmeno conservato.
        return Ok(());
    }
    let input = format!("url={address}\nusername={user}\npassword={password}\n\n");
    let change = git.change(repository, "credential", ["reject"]);
    change.about(input.into_bytes()).run().await.map(drop)
}

/// Comando con cui ssh non chiede nulla: chi non viene riconosciuto da sé non insiste. Niente se l'utente ne usa uno
/// diverso, di cui non si conoscono le opzioni.
pub async fn read_silent_ssh(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Option<OsString>, GitError> {
    let settings = read_settings(git, repository).await?;
    let last = |key: &str| {
        let found = settings.iter().rfind(|setting| setting.key == key);
        found.map(|setting| setting.value.clone())
    };
    let is_another_kind =
        last("ssh.variant").is_some_and(|kind| !["auto", "ssh"].contains(&&*kind));
    let command = match env::var("GIT_SSH_COMMAND")
        .ok()
        .or_else(|| last("core.sshcommand"))
    {
        Some(command) => command,
        None if env::var_os("GIT_SSH").is_some() => return Ok(None),
        None => "ssh".to_owned(),
    };
    let is_known = !is_another_kind && is_openssh(&command);
    Ok(is_known.then(|| format!("{command} -o BatchMode=yes").into()))
}

fn is_openssh(command: &str) -> bool {
    let command = command.trim_start();
    let quote = command
        .chars()
        .next()
        .filter(|first| ["'", "\""].iter().any(|it| it.starts_with(*first)));
    let program = match quote {
        Some(quote) => command[1..].split(quote).next(),
        None => command.split_whitespace().next(),
    };
    let name = Path::new(program.unwrap_or_default()).file_stem();
    name.is_some_and(|name| name.eq_ignore_ascii_case("ssh"))
}

#[cfg(test)]
mod tests {
    use super::{has_helper, is_openssh};
    use crate::settings::Setting;

    #[test]
    fn an_empty_helper_forgets_the_others() {
        let settings = |values: &[(&str, &str)]| -> Vec<_> {
            let settings = values.iter().map(|(key, value)| Setting {
                key: (*key).to_owned(),
                value: (*value).to_owned(),
                is_from_repository: false,
            });
            settings.collect()
        };
        assert!(!has_helper(&[]));
        assert!(has_helper(&settings(&[("credential.helper", "manager")])));
        let removed = [("credential.helper", "manager"), ("credential.helper", "")];
        assert!(!has_helper(&settings(&removed)));
        let special = [("credential.https://a.b.helper", "store")];
        assert!(has_helper(&settings(&special)));
    }

    #[test]
    fn only_openssh_understands_the_option() {
        for command in [
            "ssh",
            "ssh -i key",
            "\"C:/Program Files/OpenSSH/ssh.exe\" -4",
            "'/usr/bin/ssh'",
        ] {
            assert!(is_openssh(command), "{command}");
        }
        for command in [
            "",
            "plink",
            "tortoiseplink.exe -P 22",
            "/opt/ssh-wrapper.sh",
        ] {
            assert!(!is_openssh(command), "{command}");
        }
    }
}
