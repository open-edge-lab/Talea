//! Identificatore di un oggetto qualsiasi: il contenuto di un file, una cartella, un tag.

use std::fmt;

use talea_core::CommitId;

/// Ha la stessa forma di quello di un commit, ma non lo è: i due non si possono scambiare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectId(CommitId);

impl ObjectId {
    pub fn parse(text: &str) -> Option<Self> {
        CommitId::parse(text).map(Self)
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
