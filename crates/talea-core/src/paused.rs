//! Operazione ferma a metà.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commit_id::CommitId;

/// Operazione che aspetta l'utente, di solito per dei conflitti da risolvere.
///
/// Si legge sempre dal repository: può essere iniziata anche da un altro programma.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum PausedOperation {
    Merge {
        /// Nome di ciò che si unisce, se git lo ha scritto nel messaggio.
        from: Option<String>,
        commit: CommitId,
    },
    Rebase {
        /// Branch che si sta spostando. Assente se si era su un commit senza branch.
        branch: Option<String>,
        onto: CommitId,
        /// Commit che si sta applicando, contando da uno.
        step: u32,
        total: u32,
    },
    CherryPick {
        /// Assente se fra un commit e l'altro: il precedente è concluso e il successivo non è cominciato.
        commit: Option<CommitId>,
        /// Commit che aspettano dopo questo. Più di uno insieme li può copiare solo il terminale.
        remaining: u32,
    },
    Revert {
        commit: Option<CommitId>,
        remaining: u32,
    },
    /// Applicazione di patch ricevute per posta, iniziata dal terminale.
    ApplyPatches {
        /// Patch che si sta applicando, contando da uno.
        step: u32,
        total: u32,
    },
}
