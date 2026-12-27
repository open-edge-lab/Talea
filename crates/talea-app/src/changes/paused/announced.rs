//! File nuovi di cui lo stage conosce solo il nome (`git add -N`): qualche editor lo fa da sé.

use talea_core::{ChosenFiles, OperationError, PausedOperation};
use talea_git::{StagedFiles, announce_again, is_work_file};

use super::suspended::Suspended;
use crate::changes::ChangeTurn;
use crate::changes::local_work::{announced_files, choose};

/// Lavora su un'operazione in pausa come se quei file fossero solo nuovi: git si fermerebbe lì davanti, senza dire
/// quali sono. Alla fine li annuncia di nuovo.
pub async fn without_announced<T>(
    turn: &ChangeTurn,
    paused: &PausedOperation,
    work: impl AsyncFnOnce(Suspended) -> Result<T, OperationError>,
) -> Result<T, OperationError> {
    let suspended = Suspended::read(turn, paused).await?;
    let Some(files) = choose(announced_files(&suspended.status.unstaged))? else {
        return work(suspended).await;
    };
    let (git, layout) = (turn.git(), turn.layout());
    // Con `git reset`, se l'operazione li aveva eliminati, tornerebbe in stage la versione dell'ultimo commit.
    let staged = StagedFiles::read(git.reader(), layout, &files).await?;
    let nothing = staged.forgetting(&files.names().collect());
    nothing.restore(git, layout).await?;
    let outcome = match Suspended::read(turn, paused).await {
        Ok(suspended) => work(suspended).await,
        Err(error) => Err(error),
    };
    let present = files.iter().filter(|path| is_work_file(layout, path));
    if let Ok(present) = ChosenFiles::try_from(present.cloned().collect::<Vec<_>>())
        && let Err(error) = announce_again(git, layout, &present).await
    {
        tracing::warn!(%error, "some files are new for git, and no longer announced");
    }
    outcome
}
