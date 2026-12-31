//! File di lavoro che tornano all'ultimo commit, dopo che ne è stata fatta una copia.

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};

use crate::discard::{are_as_staged, find_obstructed};
use crate::error::GitError;
use crate::moved_files::MovedFiles;
use crate::runner::{ChangingGit, Reach};
use crate::stage::unstage_files;
use crate::staged_file::StagedFiles;
use crate::stamps::Stamps;
use crate::work_file::WorkFile;

/// Che cosa fare se qualcuno dei file non si può togliere, o è appena stato salvato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clearing {
    /// Restano tutti dove sono.
    AllOrNone,
    /// Quello resta, e si tolgono gli altri.
    WhatIsPossible,
}

/// Riporta all'ultimo commit stage e file di lavoro, ma solo per i file indicati. Quelli che il commit non contiene
/// vengono tolti: chi chiama ne ha una copia.
///
/// `git reset --hard` riscriverebbe anche i file di cui gli si è chiesto di ignorare le modifiche, e quelli cambiati
/// nel frattempo. `seen` è di prima che si guardasse se si possono togliere: uno salvato da allora non è più quello che
/// si è guardato, e resta. La risposta in quel caso è [`GitError::Outdated`]; con [`Clearing::AllOrNone`] è cambiato
/// solo lo stage.
pub async fn clear_files(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
    seen: &Stamps,
    clearing: Clearing,
) -> Result<(), GitError> {
    unstage_files(git, repository, files).await?;
    let staged = StagedFiles::read(git.reader(), repository, files).await?;
    let (known, new): (Vec<_>, Vec<_>) = files.iter().partition(|path| staged.contains(path));
    // Di un submodule lo stage ricorda solo il commit: i suoi file non riguardano questo. Un repository al posto di un
    // file invece occupa il suo posto.
    let is_file = |path: &&RepositoryPath| !staged.is_submodule(path);
    let mut known: Vec<_> = known.into_iter().filter(is_file).collect();
    let mut moved = MovedFiles::copied_elsewhere(git.reader().journal());
    let mut taken = take_all(&mut moved, repository, &new, &known);
    if taken.is_ok() && !moved.are_as_seen(seen) {
        let reason = "a file was saved while it was being put aside".to_owned();
        taken = Err(GitError::Outdated { reason });
    }
    if taken.is_err() {
        match clearing {
            Clearing::AllOrNone => {
                moved.put_back();
                return taken;
            }
            Clearing::WhatIsPossible => {
                moved.put_newer_back(seen);
                let root = repository.root();
                known.retain(|path| WorkFile::find(root, path) == WorkFile::Missing);
            }
        }
    }
    let known: Vec<_> = known.into_iter().cloned().collect();
    let written = match ChosenFiles::try_from(known) {
        Ok(known) => write_missing(git, repository, &known).await,
        Err(_) => Ok(()),
    };
    taken.and(written)
}

/// Prima quelli nuovi: possono stare in una cartella che ha preso il posto di un file.
pub(crate) fn take_all(
    moved: &mut MovedFiles,
    repository: &RepositoryLayout,
    new: &[&RepositoryPath],
    known: &[&RepositoryPath],
) -> Result<(), GitError> {
    let taken = moved.take(repository, new.iter().copied());
    moved.remove_empty_folders(repository.root());
    let free = match find_obstructed(repository, known.iter().copied()) {
        Some(path) => Err(GitError::Obstructed {
            file: path.to_string(),
        }),
        None => Ok(()),
    };
    let known = moved.take(repository, known.iter().copied());
    taken.and(free).and(known)
}

/// Scrive dei file che non ci sono, come sono in stage. Uno che intanto è comparso lo ha scritto l'utente: resta, e
/// l'operazione non riesce.
pub(crate) async fn write_missing(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
) -> Result<(), GitError> {
    const COMMAND: &str = "checkout-index";
    git.beware_of_files(files.names(), Reach::OneCommand)?;
    let names: Vec<_> = files.names().collect();
    let change = git.change(repository, COMMAND, ["--index", "-z", "--stdin"]);
    let answer = change.about(names.join("\0").into_bytes()).answer().await?;
    let may_have_failed = answer.exit_code != Some(0) || answer.has_failed_on_a_file();
    if may_have_failed && !are_as_staged(git.reader(), repository, files).await? {
        return Err(answer.into_failure(COMMAND));
    }
    Ok(())
}
