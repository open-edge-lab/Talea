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
    Commit { subject: String },
    Amend { subject: String },
    Discard { files: usize },
    DiscardLines { lines: usize },
}
