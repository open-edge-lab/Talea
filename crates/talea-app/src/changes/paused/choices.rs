//! Ciò che l'utente ha scritto nei file in conflitto, mentre l'operazione era in pausa: per risolverli, o continuando a
//! lavorarci.

use talea_core::{
    ChosenFiles, CommitId, OperationError, RepositoryPath, Resolution, WorkTreeStatus,
};
use talea_git::{StagedFiles, StashContent, create_stash, drop_stash, find_hand_written};

use super::step::Step;
use super::suspended::Suspended;
use crate::changes::ChangeTurn;
use crate::changes::local_work::parse_all;
use crate::changes::parking::Reason;
use crate::changes::unregistered::keep_unregistered_among;

/// Abbandonando l'operazione, o saltando il commit su cui si è fermata, sparirebbe: finisce in uno stash. Scegliere una
/// delle due versioni si rifà in un attimo, e non conta.
pub async fn keep_choices(
    turn: &ChangeTurn,
    suspended: &Suspended,
) -> Result<Option<CommitId>, OperationError> {
    let (git, layout, status) = (turn.git(), turn.layout(), &suspended.status);
    let mut files = parse_all(maybe_hand_written(status))?;
    // Senza un commit da cui partire non si può creare uno stash.
    let Some(head) = status.head.commit().filter(|_| !files.is_empty()) else {
        return Ok(None);
    };
    let is_open = |path: &RepositoryPath| {
        let mut open = status.conflicted.iter();
        open.any(|file| file.path == path.as_str())
    };
    let step = Step::read(turn, &suspended.paused).await?;
    // Con certe strategie sembrano conflitti risolti anche dei file che git ha unito da sé. Ma ciò che l'utente ci ha
    // scritto dopo non è in stage.
    let settled: Vec<_> = files.iter().filter(|it| !is_open(it)).cloned().collect();
    let left = step.left_among(turn, head, &settled).await?;
    let is_changed = |path: &RepositoryPath| {
        let mut changed = status.unstaged.iter();
        changed.any(|file| file.path == path.as_str())
    };
    files.retain(|path| !left.contains(path) || is_changed(path));
    let mut versions = vec![head.to_string()];
    versions.extend(step.versions().iter().map(CommitId::to_string));
    let written = find_hand_written(git, layout, &files, &versions).await?;
    if written.is_empty() {
        return Ok(None);
    }
    if let Ok(files) = ChosenFiles::try_from(written.clone()) {
        // Uno stash contiene solo ciò che git registra, e nella cartella non resteranno.
        keep_unregistered_among(turn, &files).await?;
    }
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
pub fn maybe_hand_written(status: &WorkTreeStatus) -> impl Iterator<Item = &str> {
    let is_changed = |path: &String| status.unstaged.iter().any(|file| file.path == *path);
    let resolved = status.resolved.iter();
    let resolved = resolved
        .filter(move |it| it.resolution == Resolution::Edited || is_changed(&it.path))
        .map(|it| it.path.as_str());
    let conflicted = status.conflicted.iter().map(|file| file.path.as_str());
    conflicted.chain(resolved)
}

/// Da chiamare se l'operazione è rimasta dov'era: ciò che l'utente ha scritto è ancora nei suoi file.
pub async fn forget_choices(turn: &ChangeTurn, stash: CommitId) {
    if let Err(error) = drop_stash(turn.git(), turn.layout(), stash).await {
        tracing::warn!(%error, "the choices are in their files, and also in a stash");
    }
}
