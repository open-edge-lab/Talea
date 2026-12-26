//! Programmi che git avvia da sé: hook, filtri come Git LFS, firme.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Programma che può partire mentre git lavora su un repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Program {
    /// Che cosa lo indica: un'impostazione come `filter.lfs.process`, o un hook come
    /// `hooks/pre-commit`.
    pub origin: String,
    pub command: String,
    /// Vero se l'ha scelto il repository; falso se viene dalla configurazione dell'utente o del PC.
    pub is_from_repository: bool,
}
