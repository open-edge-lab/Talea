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
    /// Vero per una copia speculare: scaricando cambiano anche i branch locali.
    pub updates_branches: bool,
}

impl Remote {
    /// Vero se ciò che si invia va da dove si riceve, e da nessun'altra parte.
    pub fn sends_where_it_receives(&self) -> bool {
        self.sends_to == [self.url.as_str()]
    }
}
