//! Repository che si trovano in questo, registrati come submodule o no.
//!
//! Per sapere se contengono modifiche git entra in ognuno di loro, e partirebbero programmi scelti dalla loro
//! configurazione, che nessuno ha visto. Succede quando un commit risulterebbe vuoto, perché git ne spiega il
//! motivo mostrando lo stato della cartella, e in ogni unione, di cui le versioni recenti salvano la partenza.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::{ConfigOverride, Git};
use crate::steps::{commits_in, read_steps};

const MODULES: &str = ".gitmodules";

/// Impostazioni con cui un comando non guarda in altri repository. Il commit a cui si trovano conta ancora:
/// ignorandolo, un'unione prenderebbe con sé quello che l'utente ha in stage.
pub(crate) async fn ignore_nested(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<ConfigOverride>, GitError> {
    let mut settings = vec![ignore("diff.ignoreSubmodules".to_owned())];
    // I commit ancora da applicare possono portarne altri.
    let steps = read_steps(repository).await?;
    let later: Vec<_> = steps.iter().flat_map(|list| commits_in(list)).collect();
    if later.is_empty() && !has_nested(repository.git_dir()).await {
        return Ok(settings);
    }
    // Ogni submodule può chiedere il contrario, con il proprio nome.
    let mut names = BTreeSet::new();
    if repository.root().join(MODULES).symlink_metadata().is_ok() {
        names.extend(read_names(git, repository, ["--file", MODULES]).await?);
    }
    for version in find_versions(git, repository, &later).await? {
        names.extend(read_names(git, repository, ["--blob", &version]).await?);
    }
    let names = names.into_iter();
    settings.extend(names.map(|name| ignore(format!("submodule.{name}.ignore"))));
    Ok(settings)
}

fn ignore(key: String) -> ConfigOverride {
    ConfigOverride {
        key,
        value: "dirty".into(),
    }
}

/// Falso se nello stage non c'è nessun repository, e sono gli unici in cui git entra. Per saperlo basta il
/// file: chiederlo a git costerebbe un comando in più a ogni commit.
async fn has_nested(git_dir: &Path) -> bool {
    /// Come si riconosce una voce di quel tipo, in ogni versione del formato.
    const MODE: [u8; 4] = 0o160_000_u32.to_be_bytes();
    match tokio::fs::read(git_dir.join("index")).await {
        Ok(stage) => stage.windows(MODE.len()).any(|bytes| bytes == MODE) || is_shared(git_dir),
        Err(error) => error.kind() != io::ErrorKind::NotFound,
    }
}

/// Vero se una parte dello stage può trovarsi in un altro file (`core.splitIndex`).
fn is_shared(git_dir: &Path) -> bool {
    let Ok(mut entries) = git_dir.read_dir() else {
        return true;
    };
    entries.any(|entry| {
        entry.map_or(true, |entry| {
            let name = entry.file_name();
            name.to_string_lossy().starts_with("sharedindex.")
        })
    })
}

/// Se il file manca dalla cartella git usa quello dello stage, o dell'ultimo commit.
async fn find_versions(
    git: &Git,
    repository: &RepositoryLayout,
    later: &[&str],
) -> Result<BTreeSet<String>, GitError> {
    let places = ["", "HEAD"].into_iter().chain(later.iter().copied());
    let wanted: Vec<_> = places.map(|place| format!("{place}:{MODULES}")).collect();
    let reading = git.reading(repository, "cat-file", ["--batch-check"]);
    let output = reading
        .about(wanted.join("\n").into_bytes())
        .output()
        .await?;
    let output = String::from_utf8_lossy(&output);
    // Per ognuno `<identificatore> blob <dimensione>`, oppure `<nome> missing`.
    let found = output.lines().filter_map(|line| {
        let (id, rest) = line.split_once(' ')?;
        let is_file = rest.starts_with("blob ") && ObjectId::parse(id).is_some();
        is_file.then(|| id.to_owned())
    });
    Ok(found.collect())
}

async fn read_names(
    git: &Git,
    repository: &RepositoryLayout,
    source: [&str; 2],
) -> Result<Vec<String>, GitError> {
    let query = ["-z", "--name-only", "--get-regexp", r"^submodule\."];
    let arguments = source.into_iter().chain(query);
    let output = match git.reading(repository, "config", arguments).output().await {
        // Non ne nomina, o non si riesce a leggere: allora neppure git ne ricava qualcosa.
        Err(GitError::Failed { .. }) => return Ok(Vec::new()),
        output => output?,
    };
    let output = String::from_utf8_lossy(&output);
    let names = output.split_terminator('\0').filter_map(|key| {
        let (name, _) = key.strip_prefix("submodule.")?.rsplit_once('.')?;
        Some(name.to_owned())
    });
    Ok(names.collect())
}

#[cfg(test)]
mod tests {
    use super::has_nested;

    #[tokio::test]
    async fn the_stage_says_whether_there_are_other_repositories() {
        let folder = tempfile::tempdir().unwrap();
        let stage = folder.path().join("index");
        assert!(!has_nested(folder.path()).await);
        std::fs::write(&stage, b"DIRC\0\0\0\x02\0\0\x81\xa4").unwrap();
        assert!(!has_nested(folder.path()).await);
        std::fs::write(&stage, b"DIRC\0\0\0\x02\0\0\xe0\0").unwrap();
        assert!(has_nested(folder.path()).await);
        // Le voci possono trovarsi in un altro file.
        std::fs::write(&stage, b"DIRC").unwrap();
        std::fs::write(folder.path().join("sharedindex.1234"), "").unwrap();
        assert!(has_nested(folder.path()).await);
    }
}
