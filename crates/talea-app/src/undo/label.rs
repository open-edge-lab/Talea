//! Come si chiama una modifica, per proporre di annullarla.

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{CommitId, Head, RepositoryPath};

/// L'interfaccia ne ricava una frase nella lingua dell'utente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum UndoLabel {
    Commit {
        subject: String,
    },
    Amend {
        subject: String,
    },
    Discard {
        files: usize,
    },
    DiscardLines {
        lines: usize,
    },
    BranchCreated {
        name: String,
    },
    Switched {
        /// Branch o commit su cui ci si è spostati.
        to: String,
    },
    BranchRenamed {
        from: String,
        to: String,
    },
    BranchDeleted {
        name: String,
    },
    TagCreated {
        name: String,
    },
    TagDeleted {
        name: String,
    },
    Stashed,
    StashApplied,
    StashPopped,
    StashDropped,
    WorkTreeAdded {
        folder: String,
    },
    WorkTreeRemoved {
        folder: String,
    },
    Merged {
        /// Branch unito in quello corrente.
        from: String,
    },
    FastForwarded {
        to: String,
    },
    Pulled {
        /// Branch remoto da cui si è ricevuto.
        from: String,
    },
    Rebased {
        onto: String,
    },
    CherryPicked {
        subject: String,
    },
    Reverted {
        subject: String,
    },
    Reset {
        to: String,
    },
    RemoteAdded {
        name: String,
    },
    RemoteRenamed {
        from: String,
        to: String,
    },
    RemoteMoved {
        name: String,
    },
    RemoteRemoved {
        name: String,
    },
    /// Un branch locale segue un altro branch remoto, o nessuno.
    Followed {
        name: String,
    },
    ConflictResolved {
        path: String,
    },
    ConflictReopened {
        path: String,
    },
}

impl UndoLabel {
    pub fn resolved(path: &RepositoryPath) -> Self {
        Self::ConflictResolved {
            path: path.to_string(),
        }
    }

    pub fn switched_to(place: &Head) -> Self {
        Self::Switched {
            to: match place {
                Head::Branch { name, .. } | Head::Unborn { name } => name.clone(),
                Head::Detached { commit } => short(*commit),
            },
        }
    }
}

/// Come si mostra un commit senza un nome.
pub fn short(commit: CommitId) -> String {
    let mut name = commit.to_string();
    name.truncate(7);
    name
}
