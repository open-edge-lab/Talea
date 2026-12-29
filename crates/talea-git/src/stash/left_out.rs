//! File che git non riscrive riprendendo uno stash, anche se l'utente li aveva sul disco: sono quelli fuori da uno
//! sparse checkout. A volte li registra solo in stage, a volte nemmeno lì, e risponde che è andata bene.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use talea_core::{ChosenFiles, CommitId, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::registered::{Registered, read_registered};
use crate::runner::{Change, ChangingGit, Reach};
use crate::settings::{is_sparse, read_settings};
use crate::stage::one_per_field;
use crate::staged_file::StagedFiles;
use crate::touched::read_renames;
use crate::version_merge::{Versions, merge_versions};
use crate::work_file::is_missing;

/// Com'è andata con i file che git ha lasciato fuori dal disco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeftOut {
    /// Quasi sempre.
    Nothing,
    Written,
    /// In questi le modifiche dello stash si scontrano con ciò che è arrivato nell'ultimo commit.
    Clashing(Vec<String>),
}

/// Scrive i file dello stash che mancano dal disco come li avrebbe rimessi git: con le modifiche dello stash, e con ciò
/// che nel frattempo è arrivato nell'ultimo commit, anche se lì hanno un altro nome. Lo stage non cambia. `incoming` sono
/// i nomi dello stash, `conflicted` quelli che git ha lasciato in conflitto: ci sono già.
pub async fn write_left_out(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    stash: CommitId,
    incoming: &BTreeSet<String>,
    conflicted: &BTreeSet<&str>,
) -> Result<LeftOut, GitError> {
    let is_left_out = |name: &str| {
        let path = RepositoryPath::parse(name);
        path.is_some_and(|path| is_missing(repository, &path)) && !conflicted.contains(name)
    };
    let names = incoming.iter().map(String::as_str);
    let names: Vec<_> = names.filter(|name| is_left_out(name)).collect();
    let reader = git.reader();
    if names.is_empty() || !is_sparse(&read_settings(reader, repository).await?) {
        return Ok(LeftOut::Nothing);
    }
    let (base, stash) = (format!("{stash}^1"), stash.to_string());
    let (before, mine, renames) = tokio::try_join!(
        read_registered(reader, repository, &base, &names),
        read_registered(reader, repository, &stash, &names),
        read_renames(reader, repository, &base, "HEAD"),
    )?;
    let renames: BTreeMap<_, _> = renames.into_iter().collect();
    // Uno che lo stash non registra lo ha eliminato l'utente.
    let changed = mine.iter().map(|(name, theirs)| {
        let place = renames.get(name).unwrap_or(name);
        (before.get(name), theirs, place.as_str())
    });
    let changed: Vec<_> = changed.filter(|(.., place)| is_left_out(place)).collect();
    let places: Vec<_> = changed.iter().map(|(.., place)| *place).collect();
    if places.is_empty() {
        return Ok(LeftOut::Nothing);
    }
    let now = read_registered(reader, repository, "HEAD", &places).await?;
    let mut wanted = BTreeMap::new();
    let mut clashing = Vec::new();
    for (base, theirs, place) in changed {
        let ours = now.get(place);
        let merged = match (base, ours) {
            (_, Some(ours)) if ours == theirs => Some(ours.clone()),
            (base, ours) if base == ours => Some(theirs.clone()),
            (Some(base), Some(ours)) => {
                let versions = Versions { base, ours, theirs };
                merge_versions(reader, repository, versions).await?
            }
            _ => None,
        };
        match merged {
            // L'ultimo commit contiene già tutto: là fuori un file senza modifiche non deve comparire.
            Some(merged) if ours == Some(&merged) => {}
            Some(merged) => {
                wanted.insert(place.to_owned(), merged);
            }
            None => clashing.push(place.to_owned()),
        }
    }
    write(git, repository, &wanted).await?;
    Ok(if !clashing.is_empty() {
        LeftOut::Clashing(clashing)
    } else if wanted.is_empty() {
        LeftOut::Nothing
    } else {
        LeftOut::Written
    })
}

/// Passa da uno stage a parte: in quello del repository può esserci un'altra versione, ed è quella giusta.
async fn write(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    versions: &BTreeMap<String, Registered>,
) -> Result<(), GitError> {
    const COMMAND: &str = "checkout-index";
    let paths = versions.keys().map(String::as_str);
    let paths: Vec<_> = paths.filter_map(RepositoryPath::parse).collect();
    let Ok(files) = ChosenFiles::try_from(paths) else {
        return Ok(());
    };
    git.beware_of_files(files.names(), Reach::OneCommand)?;
    let folder =
        tempfile::tempdir().map_err(|error| GitError::file(&std::env::temp_dir(), error))?;
    let stage = folder.path().join("index");
    let (arguments, input) = StagedFiles::registered(&files, versions).request();
    let filling = git.change(repository, "update-index", arguments);
    apart(filling, &stage).about(input).run().await?;
    // Uno che intanto è comparso lo ha scritto l'utente: senza `--force` resta com'è.
    let options = ["--ignore-skip-worktree-bits", "-z", "--stdin"];
    let writing = git.change(repository, COMMAND, options);
    let writing = apart(writing, &stage).about(one_per_field(files.iter()));
    let answer = writing.answer().await?;
    let has_failed = answer.exit_code != Some(0) || answer.has_failed_on_a_file();
    if has_failed || files.iter().any(|path| is_missing(repository, path)) {
        return Err(answer.into_failure(COMMAND));
    }
    Ok(())
}

fn apart<'a>(change: Change<'a>, stage: &Path) -> Change<'a> {
    change.with_stage(stage).without_stage().without_hooks()
}
