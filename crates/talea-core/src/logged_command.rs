//! Comandi di git eseguiti da Talea, da mostrare a chi vuole sapere che cosa fa.

use schemars::JsonSchema;
use serde::Serialize;

use crate::error::RequestId;

/// Comando eseguito, o in corso.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoggedCommand {
    /// Numero progressivo: più è alto, più è recente.
    pub id: u64,
    /// Operazione che lo ha chiesto. Manca se il lavoro continua in sottofondo.
    pub operation: Option<String>,
    /// Richiesta di cui fa parte, con lo stesso nome che ha nei log su disco.
    pub request: Option<RequestId>,
    /// Quando è cominciato, in millisecondi dal 1970.
    pub started_at: u64,
    /// Ciò che segue `git`. Mancano le opzioni con cui Talea lo protegge; le password sono nascoste.
    pub arguments: Vec<String>,
    /// File a cui si limita, se li riceve a parte. Solo i primi.
    pub files: Vec<String>,
    pub file_count: usize,
    /// Vero se riceve altri dati, che qui non compaiono.
    pub has_input: bool,
    /// Vero se può modificare il repository.
    pub is_change: bool,
    /// Manca finché è in corso.
    pub ending: Option<CommandEnding>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CommandEnding {
    pub elapsed_ms: u64,
    pub outcome: CommandOutcome,
    /// Ciò che hanno risposto git e i programmi che ha avviato. Di una lettura, solo gli errori.
    pub answer: String,
}

/// Com'è finito un comando.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CommandOutcome {
    /// `code` manca se lo ha chiuso il sistema. Diverso da zero può voler dire anche solo "no".
    Exited {
        code: Option<i32>,
    },
    /// Fermato prima della fine: dall'utente, perché durava troppo, o perché nessuno aspettava più la risposta.
    Stopped,
    NotStarted,
}
