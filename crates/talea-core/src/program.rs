//! Programmi che git avvia da sé, come hook, filtri e firme, e impostazioni che possono cambiarli.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Programma che può partire mentre git lavora su un repository, o impostazione che può farne partire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Program {
    pub kind: ProgramKind,
    /// Che cosa lo indica: un'impostazione come `filter.lfs.process`, un hook come `hooks/pre-commit`, o
    /// un'operazione in pausa come `rebase`.
    pub origin: String,
    /// Comando, o valore dell'impostazione.
    pub command: String,
    /// Impronta del contenuto, per un file: se cambia, è un altro programma con lo stesso nome.
    pub version: Option<String>,
    /// Vero se l'ha scelto il repository; falso se viene dalla configurazione dell'utente o del PC.
    pub is_from_repository: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProgramKind {
    Program,
    /// Non è un programma, ma non è neppure fra le impostazioni sicuramente innocue.
    Setting,
}
