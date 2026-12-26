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
}
