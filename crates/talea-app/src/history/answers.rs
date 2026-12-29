//! Domande sulla storia già letta.

use std::collections::HashMap;
use std::sync::Arc;

use talea_core::history::distance;
use talea_core::{AnyBranch, CommitId};

use super::loaded::{Loaded, NotYet};
use super::query::HistoryQuery;
use super::view::{HistoryView, named_branches};
use crate::operations::{
    BranchColor, BranchDistance, BranchRelation, HistoryMatches, HistoryPlace,
};

impl Loaded {
    pub fn locate(&mut self, view: &HistoryView, commit: CommitId) -> Result<HistoryPlace, NotYet> {
        let (revision, is_complete) = (self.revision(), self.is_complete());
        let (store, lanes) = self.view(view, 0)?;
        let position = store.find(commit);
        let row = lanes
            .rows()
            .iter()
            .position(|row| Some(row.position) == position);
        // Finché la storia sta arrivando, una riga non trovata può ancora comparire.
        if row.is_none() && !is_complete {
            return Err(NotYet::Reading);
        }
        Ok(HistoryPlace { revision, row })
    }

    pub fn find(
        &mut self,
        view: &HistoryView,
        query: &HistoryQuery,
    ) -> Result<HistoryMatches, NotYet> {
        self.complete()?;
        let revision = self.revision();
        self.view(view, 0)?;
        let (store, lanes) = self.latest_view()?;
        let matcher = query.matcher(&self.paths)?;
        let rows = lanes.rows().iter().enumerate();
        let found = rows.filter(|(_, row)| matcher.accepts(store, row.position));
        let rows = found.map(|(index, _)| index).collect();
        Ok(HistoryMatches { revision, rows })
    }

    pub fn colors(&mut self, view: &HistoryView) -> Result<Vec<BranchColor>, NotYet> {
        let references = Arc::clone(self.complete()?);
        let (store, lanes) = self.view(view, 0)?;
        let rows = lanes.rows().iter();
        let colors: HashMap<_, _> = rows.map(|row| (row.position, row.color)).collect();
        let shown = named_branches(&references).filter_map(|(branch, commit)| {
            let color = *colors.get(&store.find(commit)?)?;
            Some(BranchColor { branch, color })
        });
        Ok(shown.collect())
    }

    /// Autori dal più attivo.
    pub fn authors(&mut self) -> Result<Vec<String>, NotYet> {
        self.complete()?;
        let (store, lanes) = self.view(&HistoryView::default(), 0)?;
        let mut commits: HashMap<&str, usize> = HashMap::new();
        for row in lanes.rows() {
            let author = store.get(row.position).map(|commit| &*commit.author.name);
            if let Some(author) = author.filter(|author| !author.is_empty()) {
                *commits.entry(author).or_default() += 1;
            }
        }
        let mut authors: Vec<_> = commits.into_iter().collect();
        authors.sort_unstable_by(|(first, more), (second, less)| {
            less.cmp(more).then_with(|| first.cmp(second))
        });
        let names = authors.into_iter().map(|(name, _)| name.to_owned());
        Ok(names.collect())
    }

    pub fn distances(&mut self) -> Result<Vec<BranchDistance>, NotYet> {
        let references = self.complete()?;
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
        Ok(distances.collect())
    }

    /// Distanza fra il branch corrente e un altro. Niente se uno dei due non ha commit.
    pub fn relation(&mut self, branch: &AnyBranch) -> Result<Option<BranchRelation>, NotYet> {
        let references = self.complete()?;
        let other = match branch {
            AnyBranch::Local { name } => {
                let mut known = references.branches.iter();
                let known = known.find(|known| known.name == name.as_str());
                known.map(|known| known.commit)
            }
            AnyBranch::Remote { remote, name } => {
                let mut known = references.remote_branches.iter();
                let known = known
                    .find(|known| known.remote == remote.as_str() && known.name == name.as_str());
                known.map(|known| known.commit)
            }
        };
        let place = |commit: Option<CommitId>| self.store.find(commit?);
        let relation = place(references.head.commit()).zip(place(other));
        Ok(relation.map(|(current, other)| {
            let distance = distance(&self.store, current, other);
            BranchRelation {
                ahead: distance.ahead,
                behind: distance.behind,
            }
        }))
    }
}
