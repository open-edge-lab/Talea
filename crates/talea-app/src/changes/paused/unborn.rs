//! Un'operazione in pausa su un branch senza commit: lì non si può creare uno stash, e tornando indietro git svuota la
//! cartella.

use std::collections::BTreeSet;

use talea_core::{Head, OperationError};
use talea_git::{find_hand_written, staged_as_in};

use super::choices::maybe_hand_written;
use super::own_changes::changed_twice;
use super::step::Step;
use super::suspended::Suspended;
use crate::changes::ChangeTurn;
use crate::changes::local_work::parse_all;

/// File con qualcosa che è solo lì: prima l'utente deve copiarli altrove, o toglierli dallo stage. Dove c'è già un
/// commit nessuno, perché ciò che ha scritto si può conservare.
pub async fn at_risk_without_commits(
    turn: &ChangeTurn,
    suspended: &Suspended,
) -> Result<BTreeSet<String>, OperationError> {
    let (git, layout, status) = (turn.git(), turn.layout(), &suspended.status);
    if !matches!(status.head, Head::Unborn { .. }) {
        return Ok(BTreeSet::new());
    }
    let mut files = changed_twice(status);
    let step = Step::read(turn, &suspended.paused).await?;
    let versions = step.versions();
    let versions: Vec<_> = versions.iter().map(ToString::to_string).collect();
    let conflicted = parse_all(maybe_hand_written(status))?;
    let written = find_hand_written(git, layout, &conflicted, &versions).await?;
    files.extend(written.iter().map(ToString::to_string));
    // Ciò che è in stage lo ha portato l'operazione, se è come nel suo commit. Il resto è dell'utente.
    let resolved: BTreeSet<_> = status.resolved.iter().map(|it| &it.path).collect();
    let staged = status.staged.iter().map(|file| &file.path);
    let staged = staged.filter(|name| !resolved.contains(name));
    let staged = parse_all(staged.map(String::as_str))?;
    let brought = match step.applied() {
        Some(commit) => staged_as_in(git.reader(), layout, &commit.to_string(), &staged).await?,
        None => BTreeSet::new(),
    };
    let own = staged.iter().filter(|path| !brought.contains(path));
    files.extend(own.map(ToString::to_string));
    Ok(files)
}
