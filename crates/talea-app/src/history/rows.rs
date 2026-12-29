//! Righe della storia da consegnare alle interfacce.

use std::ops::Range;

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::CommitId;
use talea_core::history::{CommitKind, CommitStore, Edge, LaneRow, Lanes};

use super::loaded::{Loaded, NotYet};
use super::view::HistoryView;

/// Parte della storia da disegnare.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRows {
    /// Quando cambia, le righe ricevute prima non valgono più.
    pub revision: u64,
    /// Righe note finora: aumentano finché `isComplete` è falso.
    pub row_count: usize,
    pub is_complete: bool,
    /// Corsie che bastano quasi sempre.
    pub lane_count: usize,
    /// Riga del commit su cui si lavora, se è fra quelle note.
    pub head_row: Option<usize>,
    pub rows: Vec<HistoryRow>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRow {
    pub id: CommitId,
    pub kind: RowKind,
    pub subject: Box<str>,
    /// Vuoto per le modifiche messe da parte.
    pub author: Box<str>,
    /// Con cui un servizio riconosce chi l'ha scritto.
    pub author_email: Box<str>,
    /// Secondi dal 1970.
    pub committed_at: i64,
    pub lane: u32,
    /// 0 per la storia del branch corrente, da 1 a 5 per le altre linee.
    pub color: u8,
    /// Tratti che scendono alla riga successiva.
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RowKind {
    Commit,
    Merge,
    Stash,
}

impl Loaded {
    /// Righe richieste, appena sono note.
    pub fn rows(
        &mut self,
        view: &HistoryView,
        range: &Range<usize>,
    ) -> Result<HistoryRows, NotYet> {
        let (revision, is_complete) = (self.revision(), self.is_complete());
        let head = self
            .references()
            .and_then(|references| references.head.commit());
        let (store, lanes) = self.view(view, range.end)?;
        let head = head.and_then(|head| store.find(head));
        let rows = lanes.rows();
        let end = range.end.min(rows.len());
        let shown = rows.get(range.start.min(end)..end).unwrap_or_default();
        Ok(HistoryRows {
            revision,
            row_count: rows.len(),
            is_complete,
            lane_count: lanes.typical_width(),
            head_row: head.and_then(|head| rows.iter().position(|row| row.position == head)),
            rows: shown
                .iter()
                .filter_map(|row| describe(store, lanes, row))
                .collect(),
        })
    }
}

fn describe(store: &CommitStore, lanes: &Lanes, row: &LaneRow) -> Option<HistoryRow> {
    let commit = store.get(row.position)?;
    Some(HistoryRow {
        id: store.id(row.position),
        kind: match commit.kind {
            CommitKind::Stash => RowKind::Stash,
            CommitKind::Ordinary if commit.parents.len() > 1 => RowKind::Merge,
            CommitKind::Ordinary => RowKind::Commit,
        },
        subject: commit.subject.clone(),
        author: commit.author.name.clone(),
        author_email: commit.author.email.clone(),
        committed_at: commit.committed_at,
        lane: row.lane,
        color: row.color,
        edges: lanes.edges_below(row).to_vec(),
    })
}
