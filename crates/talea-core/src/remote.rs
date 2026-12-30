//! Altri posti in cui si trova lo stesso repository.

use schemars::JsonSchema;
use serde::Serialize;

/// Un remoto, com'è scritto nella configurazione. Gli indirizzi non contengono mai password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Remote {
    pub name: String,
    /// Da dove si riceve.
    pub url: String,
    /// Dove si invia. Di solito è lo stesso indirizzo, ma può essere un altro, o più di uno: git invia a tutti.
    pub sends_to: Vec<String>,
    /// Vero se ciò che si invia non va soltanto da dove si riceve. Lo dicono gli indirizzi veri: senza la password due
    /// diversi possono sembrare uguali.
    #[serde(skip)]
    pub sends_elsewhere: bool,
    /// Vero per una copia speculare: scaricando cambiano anche i branch o i tag dell'utente.
    pub updates_branches: bool,
}

/// Un branch o un tag di un remoto che non si scarica, perché qui git non può ricordarlo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LeftOutName {
    pub remote: String,
    pub name: String,
    pub is_tag: bool,
    pub why: WhyLeftOut,
}

/// Per git un branch è un file con il suo nome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WhyLeftOut {
    /// Il sistema non ammette un file che si chiama così.
    NotAllowed,
    /// Il percorso del suo file sarebbe troppo lungo.
    TooLong,
    /// Non si è riusciti a scriverlo: di solito perché un altro programma tiene occupato il suo file.
    NotWritten,
    /// Per il disco è lo stesso file di quest'altro.
    SameFile { other: String },
    /// Sembrerebbe questo, che un branch locale segue e che nel remoto non c'è più.
    InPlaceOf { followed: String },
}
