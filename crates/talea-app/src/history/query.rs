//! Ricerca nella storia.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::history::{CommitStore, Position, PositionSet};

use super::loaded::NotYet;
use super::paths::SearchedPaths;

/// Come in git: con meno cifre, quasi ogni parola sarebbe l'inizio di qualche SHA.
const SHORTEST_ID: usize = 4;

/// Condizioni che un commit deve rispettare tutte insieme.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct HistoryQuery {
    /// Parole da trovare nel messaggio o nell'autore, senza distinguere maiuscole e minuscole. Una
    /// di almeno quattro caratteri può anche essere l'inizio di uno SHA.
    pub text: String,
    /// Nome esatto dell'autore.
    pub author: Option<String>,
    /// Secondi dal 1970: restano i commit da quel momento in poi.
    pub since: Option<i64>,
    /// File o cartella che il commit deve cambiare, relativo alla radice e con `/` come separatore.
    ///
    /// Lo scrive l'utente: uno che porta fuori dal repository non è un errore, solo non lo cambia
    /// nessun commit.
    pub path: Option<String>,
}

impl HistoryQuery {
    /// Prepara la ricerca, se si sa già quali commit cambiano il percorso richiesto.
    pub fn matcher<'a>(&'a self, paths: &'a SearchedPaths) -> Result<Matcher<'a>, NotYet> {
        let search = |path: &'a String| {
            let changing = paths.get(path);
            changing.ok_or_else(|| NotYet::PathNotSearched(path.clone()))
        };
        let changing = self.path.as_ref().map(search).transpose()?;
        let words = self.text.split_whitespace();
        Ok(Matcher {
            query: self,
            words: words.map(str::to_lowercase).collect(),
            changing,
        })
    }
}

/// Ricerca pronta da applicare a molti commit.
#[derive(Debug)]
pub struct Matcher<'a> {
    query: &'a HistoryQuery,
    words: Vec<String>,
    /// Commit che cambiano il percorso richiesto, se ce n'è uno.
    changing: Option<&'a PositionSet>,
}

impl Matcher<'_> {
    pub fn accepts(&self, store: &CommitStore, position: Position) -> bool {
        let Some(commit) = store.get(position) else {
            return false;
        };
        let author = self.query.author.as_deref();
        let since = self.query.since;
        if author.is_some_and(|author| author != &*commit.author.name)
            || since.is_some_and(|since| commit.committed_at < since)
            || self
                .changing
                .is_some_and(|changing| !changing.contains(position))
        {
            return false;
        }
        if self.words.is_empty() {
            return true;
        }
        let subject = commit.subject.to_lowercase();
        let author = commit.author.name.to_lowercase();
        let id = store.id(position).to_string();
        self.words.iter().all(|word| {
            let is_id = word.len() >= SHORTEST_ID && id.starts_with(word.as_str());
            is_id || subject.contains(word) || author.contains(word)
        })
    }
}
