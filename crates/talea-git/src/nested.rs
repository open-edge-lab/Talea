//! Repository che si trovano in questo, registrati come submodule o no.
//!
//! Per sapere se contengono modifiche git entra in ognuno di loro, e partirebbero programmi scelti dalla loro
//! configurazione, che nessuno ha visto. Succede quando un commit risulterebbe vuoto, perché git ne spiega il
//! motivo mostrando lo stato della cartella, e in ogni unione, di cui le versioni recenti salvano la partenza.

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::{ConfigOverride, Git};

const MODULES: &str = ".gitmodules";

/// Impostazioni con cui un comando non guarda in altri repository. Il commit a cui si trovano conta ancora:
/// ignorandolo, un'unione prenderebbe con sé quello che l'utente ha in stage.
pub(crate) async fn ignore_nested(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<ConfigOverride>, GitError> {
    let mut settings = vec![ignore("diff.ignoreSubmodules".to_owned())];
    // Ogni submodule può chiedere il contrario, con il proprio nome.
    let mut names = Vec::new();
    if repository.root().join(MODULES).symlink_metadata().is_ok() {
        names = read_names(git, repository, &["--file", MODULES]).await?;
    } else if repository.work_tree().is_some() {
        names.extend(read_names(git, repository, &["--blob", ":.gitmodules"]).await?);
    }
    let names = names.into_iter();
    settings.extend(names.map(|name| ignore(format!("submodule.{name}.ignore"))));
    Ok(settings)
}

fn ignore(key: String) -> ConfigOverride {
    ConfigOverride {
        key,
        value: "dirty",
    }
}

async fn read_names(
    git: &Git,
    repository: &RepositoryLayout,
    source: &[&str],
) -> Result<Vec<String>, GitError> {
    let query = ["-z", "--name-only", "--get-regexp", r"^submodule\."];
    let arguments = source.iter().chain(&query);
    let output = match git.reading(repository, "config", arguments).output().await {
        // Non c'è, non ne nomina o non si riesce a leggere: allora neppure git ne ricava qualcosa.
        Err(GitError::Failed { .. }) => return Ok(Vec::new()),
        output => output?,
    };
    let output = String::from_utf8_lossy(&output);
    let mut names: Vec<_> = output
        .split_terminator('\0')
        .filter_map(|key| {
            let (name, _) = key.strip_prefix("submodule.")?.rsplit_once('.')?;
            Some(name.to_owned())
        })
        .collect();
    names.dedup();
    Ok(names)
}
