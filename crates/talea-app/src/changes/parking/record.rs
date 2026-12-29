//! Registrazione delle modifiche locali in uno stash.

use std::collections::BTreeSet;

use talea_core::{
    ChosenFiles, CommitId, ErrorCode, OperationError, RepositoryPath, WorkTreeStatus,
};
use talea_git::{StashContent, is_work_file, prepare_stash, store_stash};

use crate::changes::ChangeTurn;
use crate::changes::local_work::{ChangedFiles, LocalWork, Scope, parse_all};

/// Registra in uno stash le modifiche di alcuni file, e ne tiene una copia esatta. La cartella non cambia.
/// Niente se non c'è nulla che si possa mettere da parte.
pub async fn stash_files(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    files: Option<ChosenFiles>,
    message: Option<&str>,
) -> Result<Option<(ChosenFiles, LocalWork, CommitId)>, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let Some(files) = files else {
        return Ok(None);
    };
    let changed = ChangedFiles::of(status);
    let chosen: BTreeSet<_> = files.names().collect();
    let is_chosen = |name: &&str| chosen.contains(name);
    let tracked = parse_all(changed.tracked.into_iter().filter(is_chosen))?;
    let new = parse_all(changed.new.into_iter().filter(is_chosen))?;
    // Un file raggiunto attraverso un collegamento sta altrove: non appartiene a questo repository.
    let is_own = |path: &RepositoryPath| is_work_file(layout, path);
    let new: Vec<_> = new.into_iter().filter(is_own).collect();
    let Ok(files) = ChosenFiles::try_from([tracked.clone(), new.clone()].concat()) else {
        return Ok(None);
    };
    if status.head.commit().is_none() {
        let detail = "without commits the local changes cannot be put aside";
        return Err(OperationError::new(ErrorCode::NoCommits, detail));
    }
    let content = |staged| StashContent {
        head: status.head.clone(),
        staged,
        tracked: tracked.clone(),
        new,
    };
    let copying = LocalWork::keep(turn, files.clone(), Scope::FilesAndStage(status));
    // In un'allocazione a sé: è grande.
    let prepare = async |content| Box::pin(prepare_stash(git, layout, &content, message)).await;
    let (work, (stash, message)) = if status.staged.is_empty() {
        // Quasi sempre, o c'è solo il nome di un file nuovo, che uno stash non può ricordare. Comincia la copia: prende
        // le date dei file prima che lo stash li legga, e uno salvato dopo si nota.
        let preparing = async { Ok(prepare(content(None)).await?) };
        tokio::try_join!(biased; copying, preparing)?
    } else {
        let work = copying.await?;
        let tracked = ChosenFiles::try_from(tracked.clone()).ok();
        let stage = work.stage().zip(tracked);
        let stage = stage.map(|(stage, tracked)| stage.only(tracked.iter()));
        (work, prepare(content(stage)).await?)
    };
    store_stash(git, layout, stash, &message).await?;
    let copies = turn.repository().exact_copies();
    copies.remember(stash, work.clone());
    Ok(Some((files, work, stash)))
}
