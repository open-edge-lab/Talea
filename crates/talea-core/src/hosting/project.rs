//! Un progetto, per chi deve sceglierlo da un elenco.

use schemars::JsonSchema;
use serde::Serialize;

use super::ProjectPath;

/// Progetto su cui un account può lavorare.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub path: ProjectPath,
    /// Vuota se nessuno l'ha scritta.
    pub description: String,
    pub is_private: bool,
    /// Secondi dal 1970. Manca se non ci ha ancora lavorato nessuno.
    pub changed_at: Option<i64>,
    /// Da dove si clona.
    pub address: String,
}

/// Una parte dell'elenco dei progetti.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ProjectPage {
    /// Dal più recente.
    pub projects: Vec<Project>,
    /// Con che cosa chiedere la parte successiva. Manca se è l'ultima.
    pub next: Option<String>,
}
