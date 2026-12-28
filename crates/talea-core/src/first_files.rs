//! I file di un repository appena scaricato.

use schemars::JsonSchema;
use serde::Serialize;

/// Com'è andata la loro prima scrittura. La storia c'è comunque tutta.
///
/// Quelli che mancano sembrano eliminati: scartando quelle modifiche si riprova.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FirstFiles {
    Written,
    /// L'utente non ha voluto aspettare.
    Interrupted,
    /// Alcuni non si sono potuti scrivere. Il motivo lo dice git, o il programma che li converte.
    Missing {
        reason: String,
    },
}
