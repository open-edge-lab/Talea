//! Domande sulla storia già letta.

use std::collections::HashMap;
use std::sync::Arc;

use talea_core::CommitId;
use talea_core::history::distance;

use super::loaded::Loaded;
use super::query::HistoryQuery;
use super::view::{HistoryView, named_branches};
use crate::operations::{BranchColor, BranchDistance, HistoryMatches, HistoryPlace};

impl Loaded {
    pub fn locate(&mut self, view: &HistoryView, commit: CommitId) -> Option<HistoryPlace> {
        let (revision, is_complete) = (self.revision(), self.is_complete());
        let (store, lanes) = self.view(view, 0)?;
        let position = store.find(commit);
        let row = lanes
            .rows()
            .iter()
            .position(|row| Some(row.position) == position);
        // Finché la storia sta arrivando, una riga non trovata può ancora comparire.
        (row.is_some() || is_complete).then_some(HistoryPlace { revision, row })
    }

    pub fn find(&mut self, view: &HistoryView, query: &HistoryQuery) -> Option<HistoryMatches> {
        let revision = self.revision();
        if !self.is_complete() {
            return None;
        }
        let (store, lanes) = self.view(view, 0)?;
        let matcher = query.matcher();
        let rows = lanes.rows().iter().enumerate();
        let found = rows.filter(|(_, row)| matcher.accepts(store, row.position));
        let rows = found.map(|(index, _)| index).collect();
        Some(HistoryMatches { revision, rows })
    }

    pub fn colors(&mut self, view: &HistoryView) -> Option<Vec<BranchColor>> {
        if !self.is_complete() {
            return None;
        }
        let references = Arc::clone(self.references()?);
        let (store, lanes) = self.view(view, 0)?;
        let rows = lanes.rows().iter();
        let colors: HashMap<_, _> = rows.map(|row| (row.position, row.color)).collect();
        let shown = named_branches(&references).filter_map(|(branch, commit)| {
            let color = *colors.get(&store.find(commit)?)?;
            Some(BranchColor { branch, color })
        });
        Some(shown.collect())
    }

    /// Autori dal più attivo.
    pub fn authors(&mut self) -> Option<Vec<String>> {
        if !self.is_complete() {
            return None;
        }
        let (store, lanes) = self.view(&HistoryView::default(), 0)?;
        let mut commits: HashMap<&str, usize> = HashMap::new();
        for row in lanes.rows() {
            let author = store.get(row.position).map(|commit| &*commit.author);
            if let Some(author) = author.filter(|author| !author.is_empty()) {
                *commits.entry(author).or_default() += 1;
            }
        }
        let mut authors: Vec<_> = commits.into_iter().collect();
        authors.sort_unstable_by(|(first, more), (second, less)| {
            less.cmp(more).then_with(|| first.cmp(second))
        });
        Some(
            authors
                .into_iter()
                .map(|(name, _)| name.to_owned())
                .collect(),
        )
    }

    pub fn distances(&mut self) -> Option<Vec<BranchDistance>> {
        if !self.is_complete() {
            return None;
        }
        let references = self.references()?;
        let remote = references.remote_branches.iter();
        let remote =
            remote.map(|branch| (format!("{}/{}", branch.remote, branch.name), branch.commit));
        let local = references.branches.iter();
        let local = local.map(|branch| (branch.name.clone(), branch.commit));
        let known: HashMap<_, _> = local.chain(remote).collect();
        let distances = references.branches.iter().filter_map(|branch| {
            let upstream = known.get(branch.upstream.as_ref()?)?;
            let commit = self.store.find(branch.commit)?;
            let distance = distance(&self.store, commit, self.store.find(*upstream)?);
            Some(BranchDistance {
                branch: branch.name.clone(),
                ahead: distance.ahead,
                behind: distance.behind,
            })
        });
        Some(distances.collect())
    }
}
