//! Avanzamento di un comando che parla con un altro computer.

use schemars::JsonSchema;
use serde::Serialize;

/// A che punto è.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Transfer {
    pub phase: TransferPhase,
    /// Manca finché non si sa quanto lavoro c'è. Conta gli oggetti: uno solo può essere un file enorme.
    pub percent: Option<u8>,
    /// Dati già passati, all'incirca.
    pub bytes: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TransferPhase {
    /// I due computer si parlano, e decidono che cosa serve.
    Preparing,
    /// I dati passano dall'uno all'altro.
    Moving,
    /// Ciò che è arrivato si ricompone.
    Assembling,
    /// I file vengono scritti nella cartella di lavoro.
    WritingFiles,
    /// Ciò che è arrivato si unisce al branch corrente. La rete non serve più, e non ci si può fermare a metà.
    Joining,
}
