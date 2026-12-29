//! `undo.last`: annulla l'ultima modifica fatta con Talea.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{CommitMessage, OperationError, RepositoryId, Risk};

use crate::operation::Operation;
use crate::state::AppState;
use crate::undo::{UndoLabel, undo_last};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UndoLastInput {
    pub repository: RepositoryId,
    /// Numero della modifica da annullare, come lo dà `undo.next`. Se nel frattempo ce n'è stata un'altra non
    /// si annulla nulla.
    pub step: u64,
}

/// Modifica annullata.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Undone {
    pub change: UndoLabel,
    /// Messaggio del commit annullato, per poterlo riprendere.
    pub message: Option<CommitMessage>,
    /// Vero se ciò che l'utente aveva scritto per risolvere dei conflitti è ora in uno stash.
    pub are_choices_stashed: bool,
    /// File di cui la versione di prima è nel cestino: conteneva qualcosa che git non registra.
    pub kept_in_trash: Vec<String>,
}

impl Operation for UndoLastInput {
    const NAME: &'static str = "undo.last";
    const RISK: Risk = Risk::LocalWrite;

    type Output = Undone;

    async fn run(self, state: &AppState) -> Result<Undone, OperationError> {
        let turn = state.change(&self.repository).await?;
        // Durante una pausa si possono annullare le scelte: delle modifiche che aspettano parlerà la fine
        // dell'operazione.
        let waiting = turn.kept_in_trash().copies();
        let undone = undo_last(&turn, self.step).await?;
        Ok(Undone {
            change: undone.step.label,
            message: undone.step.message,
            are_choices_stashed: undone.are_choices_stashed,
            kept_in_trash: turn.kept_in_trash().take_except(&waiting).await,
        })
    }
}
