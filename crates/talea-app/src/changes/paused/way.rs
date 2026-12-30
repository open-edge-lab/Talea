//! Per quale strada si esce da un'operazione in pausa.

use talea_core::{
    CommitId, Head, OperationError, PausedOperation, ReferenceName, RepositoryLayout,
};
use talea_git::{NamedReference, Step, read_autostashes};

use super::suspended::Suspended;
use crate::changes::ChangeTurn;

#[derive(Debug, Clone)]
pub enum Way {
    /// Il branch è già al suo posto: tolti i file dell'operazione, basta dimenticarla.
    Forget,
    /// Come sopra, ma prima si torna al branch da cui era partito un rebase. Se intanto è andato avanti, resta dov'è.
    Leave(Head),
    /// Serve git: ci sono dei commit da togliere dal branch, o delle modifiche che ha messo da parte lui.
    Abort,
    /// Fa tutto git, perché dei file dell'operazione si sa troppo poco.
    Alone(Step),
}

impl Way {
    /// `has_recreated` è vero se l'utente ha riscritto dei file che un rebase aveva eliminato. Per `git checkout` sono
    /// d'intralcio anche se dove si torna non ci sono, mentre `git rebase --abort` li lascia lì. Quello però riporta
    /// indietro anche il branch: deve essere ancora dov'era.
    pub async fn find(
        turn: &ChangeTurn,
        suspended: &Suspended,
        has_recreated: bool,
    ) -> Result<Self, OperationError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        let Suspended {
            paused,
            start,
            status,
            ..
        } = suspended;
        if matches!(status.head, Head::Unborn { .. }) {
            // Git non sa tornare a un branch senza commit. Saltare l'unico in corso ha lo stesso effetto.
            return Ok(Self::Alone(Step::Skip));
        }
        if is_with_patches(layout, paused) {
            return Ok(Self::Alone(Step::Abort));
        }
        if !read_autostashes(git, layout).await.is_empty() {
            return Ok(Self::Abort);
        }
        Ok(match start {
            Some(start) if *start == status.head => Self::Forget,
            Some(start)
                if matches!(paused, PausedOperation::Rebase { .. })
                    && !has_recreated
                    && read_place(turn, start).await?.is_some() =>
            {
                Self::Leave(start.clone())
            }
            _ => Self::Abort,
        })
    }
}

/// Vero se git applica delle patch: di loro si conoscono solo i nomi dei file.
pub fn is_with_patches(repository: &RepositoryLayout, paused: &PausedOperation) -> bool {
    matches!(paused, PausedOperation::ApplyPatches { .. })
        || repository.git_dir().join("rebase-apply").exists()
}

/// Falso se durante la pausa qualcuno ha spostato o eliminato il branch da cui era partito il rebase.
pub async fn is_in_place(turn: &ChangeTurn, start: &Head) -> Result<bool, OperationError> {
    let place = read_place(turn, start).await?;
    Ok(place.is_some() && place == start.commit())
}

/// Dove si trova adesso il punto da cui era partito il rebase, se c'è ancora.
async fn read_place(turn: &ChangeTurn, start: &Head) -> Result<Option<CommitId>, OperationError> {
    match start {
        Head::Branch { name, .. } => {
            // Quel nome sta in un file, che può aver scritto chi ha preparato il repository.
            let Some(name) = ReferenceName::parse(name.as_str()) else {
                return Ok(None);
            };
            let name = NamedReference::branch(&name);
            let branch = NamedReference::read(turn.git().reader(), turn.layout(), name).await?;
            Ok(branch.commit())
        }
        Head::Detached { commit } => Ok(Some(*commit)),
        Head::Unborn { .. } => Ok(None),
    }
}
