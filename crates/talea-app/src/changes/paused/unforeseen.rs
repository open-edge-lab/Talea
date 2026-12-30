//! Un file che l'utente mette in stage proprio mentre un'operazione in pausa va avanti: git lo mette in un commit.
//! Tornando indietro sparirebbe, e l'utente non saprebbe nemmeno che era finito lì.

use std::collections::BTreeSet;

use talea_core::{CommitDetails, CommitId, Head, PausedOperation, WorkTreeStatus};
use talea_git::{Arrival, GitError, read_changed_names, read_commit, read_first_created};

use super::own_changes::only_staged;
use crate::changes::ChangeTurn;
use crate::changes::local_work::ChangedFiles;

/// Che cosa doveva nascere andando avanti.
pub struct Expected {
    /// Vero se il commit su cui ci si era fermati andava registrato. Falso se è stato saltato.
    is_concluded: bool,
    /// I commit che mancavano ancora. Comprende quello su cui ci si era fermati, se git doveva riprovarlo.
    remaining: Vec<CommitId>,
}

impl Expected {
    pub fn new(is_concluded: bool, arrivals: &[Arrival]) -> Self {
        let steps = arrivals.iter().filter_map(|arrival| match arrival {
            Arrival::Steps { commits, .. } => Some(commits.as_slice()),
            _ => None,
        });
        Self {
            is_concluded,
            remaining: steps.flatten().copied().collect(),
        }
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
            return Ok(!are_all_in(&names, &staged));
        }
        let PausedOperation::Rebase { commit, .. } = paused else {
            return Ok(false);
        };
        // Non c'era nulla da registrare: quello creato è la copia di uno che mancava. L'autore e la data git li
        // conserva, il titolo può cambiarlo un hook.
        let created = read_commit(git, layout, first).await?;
        let mut twin = None;
        for commit in &self.remaining {
            let commit = read_commit(git, layout, *commit).await?;
            if commit.author != created.author {
                continue;
            }
            if commit.subject == created.subject {
                // Di solito è il primo.
                twin = Some(commit);
                break;
            }
            twin = twin.or(Some(commit));
        }
        let Some(twin) = twin else {
            return Ok(true);
        };
        let Some(stopped) = *commit else {
            return Ok(false);
        };
        if twin.id == stopped {
            // Git lo ha riprovato: può esserci di più, o solo ciò che si è messo in stage adesso.
            let names = read_changed_names(git, layout, head, first).await?;
            let known = read_changed_names_of(turn, &twin).await?;
            return Ok(!are_all_in(
                &names,
                &known.iter().map(String::as_str).collect(),
            ));
        }
        // Creati nello stesso secondo, si distinguono dal titolo.
        let stopped = read_commit(git, layout, stopped).await?;
        let is_the_skipped = stopped.author == created.author && stopped.subject == created.subject;
        Ok(is_the_skipped && twin.subject != created.subject)
    }
}

fn are_all_in(names: &BTreeSet<String>, known: &BTreeSet<&str>) -> bool {
    names.iter().all(|name| known.contains(name.as_str()))
}

/// File cambiati da un commit rispetto al precedente.
async fn read_changed_names_of(
    turn: &ChangeTurn,
    commit: &CommitDetails,
) -> Result<BTreeSet<String>, GitError> {
    let Some(parent) = commit.parents.first() else {
        return Ok(BTreeSet::new());
    };
    read_changed_names(turn.git().reader(), turn.layout(), *parent, commit.id).await
}
