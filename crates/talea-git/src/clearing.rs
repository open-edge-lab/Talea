//! File di lavoro che tornano all'ultimo commit, dopo che ne è stata fatta una copia.

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};

use crate::discard::{are_as_staged, find_obstructed};
use crate::error::GitError;
use crate::moved_files::MovedFiles;
use crate::runner::{ChangingGit, Reach};
use crate::stage::unstage_files;
use crate::staged_file::StagedFiles;
use crate::stamps::Stamps;

/// Riporta all'ultimo commit stage e file di lavoro, ma solo per i file indicati. Quelli che il commit non
/// contiene vengono tolti: chi chiama ne ha una copia.
///
/// `git reset --hard` riscriverebbe anche i file di cui gli si è chiesto di ignorare le modifiche, e quelli cambiati nel
/// frattempo. `seen` è quando sono stati copiati: se da allora un altro programma ne ha salvato uno, la copia è vecchia e
/// risponde [`GitError::Outdated`]. In quel caso, o se un file non si può togliere, è cambiato solo lo stage.
///
/// Senza `seen` toglie tutto ciò che può, anche se un file non si lascia toccare.
pub async fn clear_files(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    files: &ChosenFiles,
    seen: Option<&Stamps>,
) -> Result<(), GitError> {
    unstage_files(git, repository, files).await?;
    let staged = StagedFiles::read(git.reader(), repository, files).await?;
    let (known, new): (Vec<_>, Vec<_>) = files.iter().partition(|path| staged.contains(path));
    // Di un submodule lo stage ricorda solo il commit: i suoi file non riguardano questo. Un repository al posto di un file
    // invece occupa il suo posto.
    let is_file = |path: &&RepositoryPath| !staged.is_submodule(path);
    let known: Vec<_> = known.into_iter().filter(is_file).collect();
    let mut moved = MovedFiles::default();
    let mut taken = take_all(&mut moved, repository, &new, &known);
    if let Some(seen) = seen {
        if taken.is_ok() && !moved.are_as_seen(seen) {
            let reason = "a file was saved while it was being put aside".to_owned();
            taken = Err(GitError::Outdated { reason });
        }
        if taken.is_err() {
            moved.put_back();
            return taken;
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
fn take_all(
    moved: &mut MovedFiles,
    repository: &RepositoryLayout,
    new: &[&RepositoryPath],
    known: &[&RepositoryPath],
) -> Result<(), GitError> {
    let taken = moved.take(repository, new.iter().copied());
    moved.remove_empty_folders(repository.root());
    if let Some(path) = find_obstructed(repository, known.iter().copied()) {
        let file = path.to_string();
        return taken.and(Err(GitError::Obstructed { file }));
    }
    taken.and(moved.take(repository, known.iter().copied()))
}

/// Scrive dei file che non ci sono, come sono in stage. Uno che intanto è comparso lo ha scritto l'utente: resta, e
/// l'operazione non riesce.
async fn write_missing(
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
