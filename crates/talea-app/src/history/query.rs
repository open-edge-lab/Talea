//! Ricerca nella storia.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::history::{CommitStore, Position};

/// Condizioni che un commit deve rispettare tutte insieme.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct HistoryQuery {
    /// Parole da trovare nel messaggio, nell'autore o all'inizio dello SHA, senza distinguere
    /// maiuscole e minuscole.
    pub text: String,
    /// Nome esatto dell'autore.
    pub author: Option<String>,
    /// Secondi dal 1970: restano i commit da quel momento in poi.
    pub since: Option<i64>,
}

impl HistoryQuery {
    pub fn matcher(&self) -> Matcher<'_> {
        Matcher {
            query: self,
            words: self
                .text
                .split_whitespace()
                .map(str::to_lowercase)
                .collect(),
        }
    }
}

/// Ricerca pronta da applicare a molti commit.
#[derive(Debug)]
pub struct Matcher<'a> {
    query: &'a HistoryQuery,
    words: Vec<String>,
}

impl Matcher<'_> {
    pub fn accepts(&self, store: &CommitStore, position: Position) -> bool {
        let Some(commit) = store.get(position) else {
            return false;
        };
        let author = self.query.author.as_deref();
        if author.is_some_and(|author| author != &*commit.author)
            || self
                .query
                .since
                .is_some_and(|since| commit.committed_at < since)
        {
            return false;
        }
        if self.words.is_empty() {
            return true;
        }
        let subject = commit.subject.to_lowercase();
        let author = commit.author.to_lowercase();
        let id = store.id(position).to_string();
        self.words.iter().all(|word| {
            subject.contains(word) || author.contains(word) || id.starts_with(word.as_str())
        })
    }
}
