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
