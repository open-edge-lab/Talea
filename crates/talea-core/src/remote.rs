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
    /// Dove si invia, se è un altro posto.
    pub push_url: Option<String>,
    /// Vero per una copia speculare: scaricando cambiano anche i branch locali.
    pub updates_branches: bool,
}
