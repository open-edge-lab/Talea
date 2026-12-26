//! Programmi con cui git converte il contenuto dei file, come Git LFS.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Comando che può partire quando git confronta o scrive i file di un repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FilterCommand {
    /// Impostazione che lo indica, per esempio `filter.lfs.process`.
    pub setting: String,
    pub command: String,
    /// Vero se l'ha scelto il repository; falso se viene dalla configurazione dell'utente o del PC.
    pub is_from_repository: bool,
}
