//! I file di un'operazione in pausa, tolti quando ci si rinuncia.

use std::collections::BTreeSet;
use std::path::Path;

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};

use crate::authorship::checked_out_from;
use crate::clearing::take_all;
use crate::error::GitError;
use crate::hidden_files::read_skipped_in;
use crate::moved_files::MovedFiles;
use crate::registered::read_registered;
use crate::runner::{ChangingGit, PATIENCE, Reach, wait_for_stage};
use crate::stage::{one_per_field, unstage_files, unstage_files_in};
use crate::staged_file::{SUBMODULE, StagedFiles};
use crate::stamps::Stamps;
use crate::work_file::is_work_file;

/// Riporta stage e file di lavoro all'ultimo commit, ma solo per i file indicati: tutti, o nessuno.
///
/// Lo stage cambia per ultimo. Se Talea si chiude a metà quei file risultano ancora dell'operazione che ce li ha messi,
/// e la si può abbandonare di nuovo. `seen` è di prima che si guardasse che cosa contengono: se uno è stato salvato da
/// allora non cambia nulla, e la risposta è [`GitError::Outdated`]. Lo stesso se qualcun altro sta usando lo stage.
pub async fn take_back(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
    seen: &Stamps,
) -> Result<(), GitError> {
    git.beware_of_files(files.names(), Reach::OneCommand)?;
    // Lo stage cambia per ultimo: accorgersi solo allora che è occupato lascerebbe i file a metà.
    wait_for_stage(repository, PATIENCE).await?;
    let folder = tempfile::tempdir().map_err(|error| GitError::file(Path::new("."), error))?;
    // Come sarà lo stage: fino alla fine serve solo per scrivere i file.
    let stage = folder.path().join("stage");
    let current = repository.git_dir().join("index");
    std::fs::copy(&current, &stage).map_err(|error| GitError::file(&current, error))?;
    unstage_files_in(git, repository, files, &stage).await?;

    let staged = StagedFiles::read(git.reader(), repository, files).await?;
    let names: Vec<_> = files.names().collect();
    let registered = read_registered(git.reader(), repository, "HEAD", &names).await?;
    // Di un submodule lo stage ricorda solo il commit: i suoi file non riguardano questo.
    let is_file = |path: &&RepositoryPath| {
        let known = registered.get(path.as_str());
        !staged.is_submodule(path) && known.is_none_or(|known| known.mode != SUBMODULE)
    };
    let is_known = |path: &&RepositoryPath| registered.contains_key(path.as_str());
    let (known, new): (Vec<_>, Vec<_>) = files.iter().filter(is_file).partition(is_known);

    // Uno sparse checkout tiene fuori dalla cartella solo quelli che già non ci sono.
    let is_there = |path: &&&RepositoryPath| is_work_file(repository, path);
    let present: BTreeSet<_> = known.iter().filter(is_there).copied().collect();
    let mut moved = MovedFiles::recorded(git.reader().journal());
    let mut taken = take_all(&mut moved, repository, &new, &known);
    if taken.is_ok() && !moved.are_as_seen(seen) {
        let reason = "a file was saved while it was being taken away".to_owned();
        taken = Err(GitError::Outdated { reason });
    }
    let written = match taken {
        Ok(()) => {
            let skipped = read_skipped_in(git.reader(), repository, &stage, &names).await?;
            let known = known.into_iter();
            let known =
                known.filter(|path| present.contains(path) || !skipped.contains(path.as_str()));
            write_from(git, repository, known.cloned().collect(), &stage).await
        }
        Err(error) => Err(error),
    };
    if let Err(error) = written {
        moved.put_back();
        return Err(error);
    }
    unstage_files(git, repository, files).await
}

/// Scrive dei file che non ci sono, come sono in uno stage a parte. Uno che intanto è comparso lo ha scritto l'utente:
/// resta.
async fn write_from(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: Vec<RepositoryPath>,
    stage: &Path,
) -> Result<(), GitError> {
    const COMMAND: &str = "checkout-index";
    if files.is_empty() {
        return Ok(());
    }
    // Un file di cui l'utente ha nascosto le modifiche (`--skip-worktree`) sarebbe saltato in silenzio.
    let options = ["--index", "--ignore-skip-worktree-bits", "-z", "--stdin"];
    let change = git.change(repository, COMMAND, options);
    let change = change.with_stage(stage).without_stage();
    let input = one_per_field(&files);
    let answer = change.about(input).answer().await?;
    if answer.exit_code == Some(0) && !answer.has_failed_on_a_file() {
        return Ok(());
    }
    // Un filtro può scrivere le stesse parole di git: se è andata male lo dicono i file.
    let count = files.len();
    if checked_out_from(git, repository, "HEAD", files)
        .await?
        .len()
        == count
    {
        Ok(())
    } else {
        Err(answer.into_failure(COMMAND))
    }
}
