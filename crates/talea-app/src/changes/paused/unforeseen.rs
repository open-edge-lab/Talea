//! Un file che l'utente mette in stage proprio mentre un'operazione in pausa va avanti: git lo mette in un commit.
//! Tornando indietro sparirebbe, e l'utente non saprebbe nemmeno che era finito lì.

use std::collections::BTreeSet;

use talea_core::{CommitId, Head, PausedOperation, WorkTreeStatus};
use talea_git::{
    Arrival, GitError, has_copy_of, is_to_be_retried, read_changed_names, read_commit,
    read_first_created,
};

use super::own_changes::only_staged;
use crate::changes::ChangeTurn;
use crate::changes::local_work::ChangedFiles;

/// Che cosa doveva nascere andando avanti.
pub struct Expected {
    /// Vero se il commit su cui ci si era fermati andava registrato. Falso se è stato saltato.
    is_concluded: bool,
    /// Vero se non era nemmeno cominciato, e git lo riprova.
    is_retried: bool,
    /// Gli altri che mancavano ancora. Niente se il loro elenco non si è capito, o non c'è.
    remaining: Option<Vec<CommitId>>,
}

impl Expected {
    pub async fn read(
        turn: &ChangeTurn,
        paused: &PausedOperation,
        is_concluded: bool,
        arrivals: &[Arrival],
    ) -> Result<Self, GitError> {
        let is_retried = match stopped_at(paused) {
            Some(commit) if is_concluded => is_to_be_retried(turn.layout(), commit).await?,
            _ => false,
        };
        let mut remaining = Some(Vec::new());
        for arrival in arrivals {
            match arrival {
                Arrival::Steps { commits, .. } => remaining = Some(commits.clone()),
                Arrival::Unknown => remaining = None,
                _ => {}
            }
        }
        Ok(Self {
            is_concluded,
            is_retried,
            remaining,
        })
    }

    /// Vero se nel primo dei commit appena creati c'è dell'altro. Nel dubbio sì: resta tutto, ma non si può annullare.
    pub async fn is_exceeded(
        &self,
        turn: &ChangeTurn,
        paused: &PausedOperation,
        before: &WorkTreeStatus,
        after: &Head,
    ) -> bool {
        let (Some(head), Some(after)) = (before.head.commit(), after.commit()) else {
            return false;
        };
        let found = self.look_into(turn, paused, before, (head, after)).await;
        found.unwrap_or_else(|error| {
            tracing::warn!(%error, "what is inside a new commit is unknown");
            true
        })
    }

    async fn look_into(
        &self,
        turn: &ChangeTurn,
        paused: &PausedOperation,
        before: &WorkTreeStatus,
        (head, after): (CommitId, CommitId),
    ) -> Result<bool, GitError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        let Some(first) = read_first_created(git, layout, head, after).await? else {
            return Ok(false);
        };
        let staged = only_staged(before);
        let staged = ChangedFiles::of(&staged).tracked;
        let is_merge = matches!(paused, PausedOperation::Merge { .. });
        if is_merge || self.is_concluded && !staged.is_empty() {
            let names = read_changed_names(git, layout, head, first).await?;
            return Ok(!names.iter().all(|name| staged.contains(name.as_str())));
        }
        // Non c'era nulla da registrare: ciò che è nato è la copia di un commit che mancava. L'autore e la data git li
        // conserva, il titolo può cambiarlo un hook.
        let Some(stopped) = stopped_at(paused) else {
            return Ok(false);
        };
        let stopped = read_commit(git, layout, stopped).await?;
        let created = read_commit(git, layout, first).await?;
        if self.is_retried {
            // Può contenere di più, o solo ciò che si è messo in stage adesso.
            let is_it = created.author == stopped.author;
            return Ok(is_it && brings_more(turn, (head, first), Some(stopped.id)).await?);
        }
        let Some(remaining) = &self.remaining else {
            return has_copy_of(git, layout, (head, after), &stopped).await;
        };
        let mut has_twin = false;
        for commit in remaining {
            let commit = read_commit(git, layout, *commit).await?;
            let is_twin = commit.author == created.author;
            if is_twin && commit.subject == created.subject {
                // Di solito è il primo.
                return Ok(false);
            }
            has_twin |= is_twin;
        }
        // Creati nello stesso secondo, si distinguono dal titolo.
        let is_the_skipped = stopped.author == created.author && stopped.subject == created.subject;
        if has_twin && !is_the_skipped {
            return Ok(false);
        }
        // Una correzione (`fixup`) finisce nel commit di prima, che conserva autore e data.
        brings_more(turn, (head, first), remaining.first().copied()).await
    }
}

/// Commit su cui un rebase si è fermato.
pub fn stopped_at(paused: &PausedOperation) -> Option<CommitId> {
    match paused {
        PausedOperation::Rebase { commit, .. } => *commit,
        _ => None,
    }
}

/// Vero se fra i due commit è cambiato un file che `expected` non tocca.
async fn brings_more(
    turn: &ChangeTurn,
    (head, first): (CommitId, CommitId),
    expected: Option<CommitId>,
) -> Result<bool, GitError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let mut known = BTreeSet::new();
    if let Some(expected) = expected {
        let parents = read_commit(git, layout, expected).await?.parents;
        if let Some(parent) = parents.first() {
            known = read_changed_names(git, layout, *parent, expected).await?;
        }
    }
    let names = read_changed_names(git, layout, head, first).await?;
    Ok(!names.is_subset(&known))
}
