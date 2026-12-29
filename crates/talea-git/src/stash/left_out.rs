//! File che git non riscrive riprendendo uno stash, anche se l'utente li aveva sul disco: sono quelli fuori da uno
//! sparse checkout. A volte li registra solo in stage, a volte nemmeno lì, e risponde che è andata bene.

use std::collections::BTreeMap;
use std::path::Path;

use talea_core::{ChosenFiles, CommitId, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::registered::{Registered, read_registered};
use crate::runner::{Change, ChangingGit, Reach};
use crate::stage::one_per_field;
use crate::staged_file::StagedFiles;
use crate::version_merge::{Versions, merge_versions};
use crate::work_file::is_missing;

/// Scrive dei file che mancano dal disco come li avrebbe rimessi git: con le modifiche dello stash, e con ciò che nel
/// frattempo è arrivato nell'ultimo commit. Lo stage non cambia. Restituisce i nomi di quelli in cui le due cose si
/// scontrano, che restano da scrivere.
pub async fn write_left_out(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    stash: CommitId,
    files: &ChosenFiles,
) -> Result<Vec<String>, GitError> {
    let names: Vec<_> = files.names().collect();
    let (base, stash) = (format!("{stash}^1"), stash.to_string());
    let reader = git.reader();
    let (before, now, mine) = tokio::try_join!(
        read_registered(reader, repository, &base, &names),
        read_registered(reader, repository, "HEAD", &names),
        read_registered(reader, repository, &stash, &names),
    )?;
    let mut wanted = BTreeMap::new();
    let mut clashing = Vec::new();
    for name in names {
        let Some(theirs) = mine.get(name) else {
            continue;
        };
        let merged = match (before.get(name), now.get(name)) {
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
            Some(merged) if now.get(name) == Some(&merged) => {}
            Some(merged) => {
                wanted.insert(name.to_owned(), merged);
            }
            None => clashing.push(name.to_owned()),
        }
    }
    write(git, repository, &wanted).await?;
    Ok(clashing)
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
