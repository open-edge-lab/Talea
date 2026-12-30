//! Andare oltre il commit su cui si è fermata un'operazione, quando non c'è nulla da registrare.
//!
//! Se nello stage c'è qualcosa, `git rebase --continue` ne fa un commit, con il messaggio e l'autore di quello su cui
//! si è fermato, e `git cherry-pick --skip` lo toglie anche dalla cartella. Ma qui può averlo messo lì solo l'utente,
//! proprio adesso. Perciò prima si porta git dove, trovandolo, si rifiuta.

use std::io::ErrorKind;
use std::path::PathBuf;

use talea_core::{PausedOperation, RepositoryLayout};

use crate::error::GitError;
use crate::paused::read_paused;
use crate::runner::{ChangingGit, Git};
use crate::steps::{is_to_be_retried, leave_out_next};
use crate::work_file::remove;

/// Il messaggio del commit su cui si è fermato un rebase, tolto a git: senza, non può registrare nulla.
pub struct WithheldMessage {
    place: PathBuf,
    aside: PathBuf,
}

impl WithheldMessage {
    /// Niente se non c'è: lo scrivono solo i rebase che non lavorano con le patch.
    pub fn take(repository: &RepositoryLayout) -> Result<Option<Self>, GitError> {
        let folder = repository.git_dir().join("rebase-merge");
        let place = folder.join("message");
        // Alla fine git elimina tutta la cartella.
        let aside = folder.join("talea-message");
        match std::fs::rename(&place, &aside) {
            Ok(()) => Ok(Some(Self { place, aside })),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(GitError::file(&place, error)),
        }
    }

    /// Da chiamare quando git ha finito. Vero se non è andato avanti: quel commit è ancora da decidere, e il messaggio
    /// torna al suo posto.
    pub async fn settle(
        self,
        git: &Git,
        repository: &RepositoryLayout,
        paused: &PausedOperation,
    ) -> Result<bool, GitError> {
        if !self.aside.exists() {
            return Ok(false);
        }
        let now = read_paused(git, repository).await?;
        let is_here = now.is_some_and(|now| now.is_same_stop(paused));
        // Fermandosi altrove git ne scrive un altro, o nessuno se lì non c'è nulla da registrare.
        if self.place.exists() || !is_here {
            remove(&self.aside).map_err(|error| GitError::file(&self.aside, error))?;
            return Ok(false);
        }
        let back = std::fs::rename(&self.aside, &self.place);
        back.map_err(|error| GitError::file(&self.place, error))?;
        Ok(true)
    }
}

/// Dimentica il commit su cui ci si è fermati, senza toccare i file: li ha già tolti chi chiama.
pub async fn forget_stopped(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    paused: &PausedOperation,
) -> Result<(), GitError> {
    let name = match paused {
        PausedOperation::CherryPick {
            commit: Some(_), ..
        } => Some("CHERRY_PICK_HEAD"),
        PausedOperation::Revert {
            commit: Some(_), ..
        } => Some("REVERT_HEAD"),
        _ => None,
    };
    if let Some(name) = name {
        let forgetting = git.change(repository, "update-ref", ["--no-deref", "-d", name]);
        forgetting.without_stage().run().await?;
    }
    // Saltando, git dimentica anche l'unione che stava rifacendo. Continuando no: alla fine sembrerebbe un'unione da
    // concludere, senza nulla dentro, e `rerere` imparerebbe che il conflitto si risolve rinunciando al commit.
    let forgetting = git.change(repository, "merge", ["--quit"]);
    forgetting.without_stage().run().await?;
    match paused {
        PausedOperation::Rebase {
            commit: Some(commit),
            ..
        } if is_to_be_retried(repository, *commit).await? => leave_out_next(repository).await,
        _ => Ok(()),
    }
}
