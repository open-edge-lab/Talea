//! Nome ed email con cui si firmano i commit.

use talea_core::{Identity, IdentityScope, KnownIdentity, RepositoryLayout};

use crate::error::GitError;
use crate::runner::{ChangingGit, Git};

const COMMAND: &str = "config";
const NAME: &str = "user.name";
const EMAIL: &str = "user.email";

/// Identità in uso nel repository. Può mancare, del tutto o in parte.
pub async fn read_identity(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<KnownIdentity, GitError> {
    let read = async |key: &'static str| {
        let reading = git.reading(repository, COMMAND, ["--get", key]);
        match reading.output().await {
            Ok(value) => {
                let value = String::from_utf8_lossy(&value).trim().to_owned();
                Ok(Some(value).filter(|value| !value.is_empty()))
            }
            // È la risposta prevista quando l'impostazione non esiste.
            Err(GitError::Failed {
                exit_code: Some(1), ..
            }) => Ok(None),
            Err(error) => Err(error),
        }
    };
    let (name, email) = tokio::try_join!(read(NAME), read(EMAIL))?;
    Ok(KnownIdentity { name, email })
}

pub async fn save_identity(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    identity: &Identity,
    scope: IdentityScope,
) -> Result<(), GitError> {
    let place = match scope {
        IdentityScope::Everywhere => "--global",
        IdentityScope::OnlyHere => "--local",
    };
    // Uno alla volta: git prenota il file della configurazione.
    for (key, value) in [(NAME, identity.name()), (EMAIL, identity.email())] {
        let arguments = [place, "--replace-all", key, value];
        git.change(repository, COMMAND, arguments).run().await?;
    }
    Ok(())
}
