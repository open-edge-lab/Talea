//! Come si chiama una modifica, per proporre di annullarla.

use schemars::JsonSchema;
use serde::Serialize;

/// L'interfaccia ne ricava una frase nella lingua dell'utente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum UndoLabel {
    Commit {
        subject: String,
    },
    Amend {
        subject: String,
    },
    Discard {
        files: usize,
    },
    DiscardLines {
        lines: usize,
    },
    BranchCreated {
        name: String,
    },
    Switched {
        /// Branch o commit su cui ci si è spostati.
        to: String,
    },
    BranchRenamed {
        from: String,
        to: String,
    },
    BranchDeleted {
        name: String,
    },
    TagCreated {
        name: String,
    },
    TagDeleted {
        name: String,
    },
    Stashed,
    StashApplied,
    StashPopped,
    StashDropped,
    WorkTreeAdded {
        folder: String,
    },
    WorkTreeRemoved {
        folder: String,
    },
    Merged {
        /// Branch unito in quello corrente.
        from: String,
    },
    FastForwarded {
        to: String,
    },
    Rebased {
        onto: String,
    },
    CherryPicked {
        subject: String,
    },
    Reverted {
        subject: String,
    },
    Reset {
        to: String,
    },
    ConflictResolved {
        path: String,
    },
    ConflictReopened {
        path: String,
    },
}

impl UndoLabel {
    /// Vero per le scelte sui conflitti, che hanno senso solo finché l'operazione è in pausa.
    pub fn is_about_a_conflict(&self) -> bool {
        matches!(
            self,
            Self::ConflictResolved { .. } | Self::ConflictReopened { .. }
        )
    }
}
