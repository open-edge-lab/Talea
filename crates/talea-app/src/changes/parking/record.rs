//! Registrazione delle modifiche locali in uno stash.

use std::collections::BTreeSet;

use talea_core::{
    ChosenFiles, CommitId, ErrorCode, OperationError, RepositoryPath, WorkTreeStatus,
};
use talea_git::{StashContent, create_stash, is_work_file};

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
    let work = LocalWork::keep(turn, files.clone(), Scope::FilesAndStage(status)).await?;
    // Di solito in stage non c'è nulla, o solo il nome di un file nuovo, che uno stash non può ricordare.
    let staged = match (work.stage(), ChosenFiles::try_from(tracked.clone())) {
        (Some(stage), Ok(tracked)) if !status.staged.is_empty() => Some(stage.only(tracked.iter())),
        _ => None,
    };
    let content = StashContent {
        head: status.head.clone(),
        staged,
        tracked,
        new,
    };
    let stash = create_stash(git, layout, &content, message).await?;
    let copies = turn.repository().exact_copies();
    copies.remember(stash, work.clone());
    Ok(Some((files, work, stash)))
}
