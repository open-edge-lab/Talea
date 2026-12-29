//! Commit già letti.

use std::collections::HashMap;
use std::sync::Arc;

use smallvec::SmallVec;

use crate::commit_id::CommitId;

/// Chi ha scritto un commit, come si è presentato a git. Per un servizio a riconoscerlo è l'email.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Author {
    pub name: Box<str>,
    pub email: Box<str>,
}

/// Commit come lo descrive git, con ciò che serve a mostrarlo in una riga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedCommit {
    pub id: CommitId,
    pub parents: Vec<CommitId>,
    pub author: Arc<Author>,
    /// Momento in cui è entrato nella storia, in secondi dal 1970.
    pub committed_at: i64,
    pub subject: Box<str>,
    pub kind: CommitKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitKind {
    Ordinary,
    /// Modifiche messe da parte: git le conserva come commit fuori dai branch.
    Stash,
}

/// Posto di un commit nell'archivio. Non cambia mai, anche quando se ne aggiungono altri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Position(pub(super) usize);

/// Archivio dei commit letti finora.
///
/// Un commit non cambia mai: gli aggiornamenti aggiungono soltanto, e ciò che è già qui resta
/// valido. Un genitore riceve il suo posto appena un figlio lo nomina, prima di essere letto.
#[derive(Debug, Default)]
pub struct CommitStore {
    ids: Vec<CommitId>,
    commits: Vec<Option<StoredCommit>>,
    positions: HashMap<CommitId, Position>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCommit {
    pub parents: SmallVec<[Position; 2]>,
    pub author: Arc<Author>,
    pub committed_at: i64,
    pub subject: Box<str>,
    pub kind: CommitKind,
}

impl CommitStore {
    pub fn insert(&mut self, commit: LoggedCommit) -> Position {
        let position = self.reserve(commit.id);
        let parents = commit
            .parents
            .into_iter()
            .map(|parent| self.reserve(parent))
            .collect();
        self.commits[position.0] = Some(StoredCommit {
            parents,
            author: commit.author,
            committed_at: commit.committed_at,
            subject: commit.subject,
            kind: commit.kind,
        });
        position
    }

    fn reserve(&mut self, id: CommitId) -> Position {
        *self.positions.entry(id).or_insert_with(|| {
            self.ids.push(id);
            self.commits.push(None);
            Position(self.ids.len() - 1)
        })
    }

    /// Commit letto. Manca se finora lo ha solo nominato un figlio: in un clone parziale della
    /// storia può non arrivare mai.
    pub fn get(&self, position: Position) -> Option<&StoredCommit> {
        self.commits[position.0].as_ref()
    }

    pub fn id(&self, position: Position) -> CommitId {
        self.ids[position.0]
    }

    /// Posto di un commit già letto.
    pub fn find(&self, id: CommitId) -> Option<Position> {
        let position = *self.positions.get(&id)?;
        self.get(position).map(|_| position)
    }

    /// Genitori già letti di un commit.
    pub fn parents(&self, position: Position) -> impl Iterator<Item = Position> + '_ {
        self.get(position)
            .into_iter()
            .flat_map(|commit| &commit.parents)
            .copied()
            .filter(|parent| self.get(*parent).is_some())
    }

    /// Posti occupati, compresi quelli dei genitori non ancora letti.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
}
