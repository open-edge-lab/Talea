//! Ciò che l'utente ha scritto nei file in conflitto, mentre l'operazione era in pausa: per risolverli, o continuando a
//! lavorarci.

use talea_core::{
    ChosenFiles, CommitId, OperationError, RepositoryPath, Resolution, WorkTreeStatus,
};
use talea_git::{
    StagedFiles, StashContent, create_stash, drop_stash, find_hand_written, read_paused,
};

use super::step::Step;
use super::suspended::Suspended;
use crate::changes::ChangeTurn;
use crate::changes::local_work::parse_all;
use crate::changes::parking::Reason;

/// Abbandonando l'operazione sparirebbe: finisce in uno stash. Scegliere una delle due versioni si rifà in un attimo, e non
/// conta.
pub async fn keep_choices(
    turn: &ChangeTurn,
    suspended: &Suspended,
) -> Result<Option<CommitId>, OperationError> {
    let (git, layout, status) = (turn.git(), turn.layout(), &suspended.status);
    let files = parse_all(maybe_hand_written(status))?;
    // Senza un commit da cui partire non si può creare uno stash.
    let Some(head) = status.head.commit().filter(|_| !files.is_empty()) else {
        return Ok(None);
    };
    let step = Step::read(turn, &suspended.paused).await?;
    let mut versions = vec![head.to_string()];
    versions.extend(step.versions().iter().map(CommitId::to_string));
    let written = find_hand_written(git, layout, &files, &versions).await?;
    if written.is_empty() {
        return Ok(None);
    }
    let is_open = |path: &RepositoryPath| {
        let mut open = status.conflicted.iter();
        open.any(|file| file.path == path.as_str())
    };
    // Di un conflitto ancora aperto in stage ci sono solo le versioni di partenza.
    let settled = written.iter().filter(|path| !is_open(path)).cloned();
    let staged = match ChosenFiles::try_from(settled.collect::<Vec<_>>()) {
        Ok(files) => Some(StagedFiles::read(git.reader(), layout, &files).await?),
        Err(_) => None,
    };
    let content = StashContent {
        head: status.head.clone(),
        staged,
        tracked: written,
        new: Vec::new(),
    };
    let title = Reason::undoing(true).title();
    let stash = create_stash(git, layout, &content, Some(title)).await?;
    Ok(Some(stash))
}

/// File che possono contenere qualcosa che non c'è altrove.
fn maybe_hand_written(status: &WorkTreeStatus) -> impl Iterator<Item = &str> {
    let is_changed = |path: &String| status.unstaged.iter().any(|file| file.path == *path);
    let resolved = status.resolved.iter();
    let resolved = resolved
        .filter(move |it| it.resolution == Resolution::Edited || is_changed(&it.path))
        .map(|it| it.path.as_str());
    let conflicted = status.conflicted.iter().map(|file| file.path.as_str());
    conflicted.chain(resolved)
}

/// L'operazione è rimasta in pausa: ciò che l'utente ha scritto è ancora nei suoi file.
pub async fn forget_choices(turn: &ChangeTurn, stash: CommitId) -> Result<bool, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let is_paused = read_paused(git.reader(), layout).await?.is_some();
    if is_paused && let Err(error) = drop_stash(git, layout, stash).await {
        tracing::warn!(%error, "the choices are in their files, and also in a stash");
    }
    Ok(!is_paused)
}
