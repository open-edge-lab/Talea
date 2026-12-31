//! Stato della cartella di lavoro.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::paused::PausedOperation;
use crate::repository::Head;

/// Differenze fra ultimo commit, stage e cartella di lavoro.
///
/// Un file con modifiche sia in stage sia fuori compare in entrambi gli elenchi, come nella
/// schermata di commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkTreeStatus {
    pub head: Head,
    /// Branch remoto seguito, se configurato.
    pub upstream: Option<Upstream>,
    pub stash_count: u32,
    /// Merge, rebase o altro che aspetta l'utente.
    pub paused: Option<PausedOperation>,
    pub staged: Vec<FileChange>,
    pub unstaged: Vec<FileChange>,
    pub untracked: Vec<String>,
    pub conflicted: Vec<ConflictedFile>,
    /// Conflitti già risolti, finché l'operazione che li ha creati è in pausa o ne restano altri.
    pub resolved: Vec<ResolvedConflict>,
}

/// Branch remoto seguito da quello corrente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Upstream {
    /// Confrontabile con il branch locale.
    Tracked {
        name: String,
        ahead: u32,
        behind: u32,
    },
    /// Configurato, ma non presente fra i branch remoti conosciuti.
    Gone { name: String },
}

/// Modifica di un singolo file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FileChange {
    /// Percorso relativo alla radice del repository, con `/` come separatore.
    pub path: String,
    pub change: ChangeKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    /// Per esempio da file normale a collegamento simbolico.
    TypeChanged,
    Renamed {
        from: String,
    },
    Copied {
        from: String,
    },
}

/// File con un conflitto ancora da risolvere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ConflictedFile {
    pub path: String,
    pub conflict: ConflictKind,
}

/// Conflitto già risolto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ResolvedConflict {
    pub path: String,
    pub resolution: Resolution,
}

/// Come è stato risolto un conflitto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    /// Con la versione di una delle due parti, dove si scontravano.
    Ours,
    Theirs,
    /// A mano.
    Edited,
}

/// Una delle due parti di un conflitto: "nostra" è quella corrente, "loro" quella in arrivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConflictSide {
    Ours,
    Theirs,
}

/// Che cosa hanno fatto al file le due parti: "nostra" è quella corrente, "loro" quella in arrivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    BothModified,
    BothAdded,
    BothDeleted,
    AddedByUs,
    AddedByThem,
    DeletedByUs,
    DeletedByThem,
}
