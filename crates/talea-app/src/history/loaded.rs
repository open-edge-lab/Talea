//! Ciò che si sa della storia in un certo momento.

use std::collections::VecDeque;
use std::sync::Arc;

use talea_core::history::{
    CommitKind, CommitStore, EdgeStyle, LaneCommit, Lanes, Link, LoggedCommit, Position,
};
use talea_core::{CommitId, OperationError, References};

use super::paths::SearchedPaths;
use super::view::{HistoryView, arrange, visible_commits};

/// Viste tenute pronte: quella normale e le ultime usate per filtrare o isolare.
const KEPT_VIEWS: usize = 4;

#[derive(Debug, Default)]
pub struct Loaded {
    pub(super) store: CommitStore,
    references: Option<Arc<References>>,
    stage: Stage,
    /// Cambia quando le righe già consegnate non valgono più.
    revision: u64,
    /// Dalla usata più di recente.
    views: VecDeque<(HistoryView, Lanes)>,
    pub(super) paths: SearchedPaths,
}

#[derive(Debug, Default)]
enum Stage {
    #[default]
    NotStarted,
    /// Prima lettura: le righe si aggiungono nell'ordine di arrivo.
    Appearing(Box<Appearing>),
    /// Arrivano i commit nuovi: di solito pochi, quindi chi chiede le righe aspetta la fine.
    Updating,
    Complete,
    Failed(OperationError),
}

/// Perché una domanda sulla storia non ha ancora risposta.
#[derive(Debug, PartialEq, Eq)]
pub enum NotYet {
    /// I commit stanno ancora arrivando.
    Reading,
    /// Va prima chiesto a git quali commit cambiano questo percorso.
    PathNotSearched(String),
}

/// Commit da chiedere a git.
#[derive(Debug, PartialEq, Eq)]
pub struct Missing {
    pub tips: Vec<CommitId>,
    pub known: Vec<CommitId>,
}

impl Loaded {
    /// Vero anche dopo una lettura fallita: si riprova quando si rileggono i riferimenti, non a ogni
    /// domanda.
    pub fn is_started(&self) -> bool {
        !matches!(self.stage, Stage::NotStarted)
    }

    /// Fallimento dell'ultima lettura, se non è riuscita.
    pub fn check(&self) -> Result<(), OperationError> {
        match &self.stage {
            Stage::Failed(error) => Err(error.clone()),
            _ => Ok(()),
        }
    }

    pub fn is_complete(&self) -> bool {
        matches!(self.stage, Stage::Complete)
    }

    /// Per le domande che hanno senso solo quando si conosce tutta la storia.
    pub(super) fn complete(&self) -> Result<&Arc<References>, NotYet> {
        let references = self.references.as_ref().filter(|_| self.is_complete());
        references.ok_or(NotYet::Reading)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn references(&self) -> Option<&Arc<References>> {
        self.references.as_ref()
    }

    /// Adotta i riferimenti appena letti e dice quali commit mancano.
    pub fn follow(&mut self, references: Arc<References>) -> Option<Missing> {
        let is_reading = matches!(self.stage, Stage::Appearing(_) | Stage::Updating);
        if self.references.as_ref() == Some(&references) && (is_reading || self.is_complete()) {
            return None;
        }
        let known = match (&self.references, self.is_complete()) {
            (Some(previous), true) => tips(previous),
            _ => Vec::new(),
        };
        for stash in &references.stashes {
            self.store.insert(LoggedCommit {
                id: stash.commit,
                parents: vec![stash.base],
                author: "".into(),
                committed_at: stash.created_at,
                subject: stash.message.as_str().into(),
                kind: CommitKind::Stash,
            });
        }
        self.paths.clear();
        let tips = tips(&references);
        let is_first = known.is_empty();
        self.stage = if is_first {
            self.revision += 1;
            self.views.clear();
            Stage::Appearing(Box::new(Appearing::new(&self.store, &references)))
        } else {
            Stage::Updating
        };
        self.references = Some(references);
        if !is_first && tips.iter().all(|tip| self.store.find(*tip).is_some()) {
            self.finish(Ok(()));
            return None;
        }
        Some(Missing { tips, known })
    }

    pub fn receive(&mut self, commits: Vec<LoggedCommit>) {
        for commit in commits {
            let (id, first_parent) = (commit.id, commit.parents.first().copied());
            let position = self.store.insert(commit);
            if let Stage::Appearing(appearing) = &mut self.stage {
                appearing.add(&self.store, position, id, first_parent);
            }
        }
    }

    pub fn finish(&mut self, outcome: Result<(), OperationError>) {
        let stage = match outcome {
            Ok(()) => Stage::Complete,
            Err(error) => Stage::Failed(error),
        };
        let previous = std::mem::replace(&mut self.stage, stage);
        let Some(references) = self.references.clone().filter(|_| self.is_complete()) else {
            return;
        };
        let view = HistoryView::default();
        let ordered = visible_commits(&self.store, &references, &view);
        // Di solito l'ordine di arrivo era già quello giusto: allora nulla si muove.
        if let Stage::Appearing(appearing) = previous {
            let shown = appearing.lanes.rows().iter().map(|row| row.position);
            if shown.eq(ordered.iter().copied()) {
                self.views.push_front((view, appearing.lanes));
                return;
            }
        }
        self.revision += 1;
        self.views.clear();
    }

    /// Dispone le righe di una vista. Risponde quando ce ne sono almeno `needed`, oppure quando la
    /// storia è completa.
    pub fn view(
        &mut self,
        view: &HistoryView,
        needed: usize,
    ) -> Result<(&CommitStore, &Lanes), NotYet> {
        if let Stage::Appearing(appearing) = &self.stage {
            let lanes = &appearing.lanes;
            let is_enough = *view == HistoryView::default() && lanes.rows().len() >= needed;
            return is_enough
                .then_some((&self.store, lanes))
                .ok_or(NotYet::Reading);
        }
        let references = Arc::clone(self.complete()?);
        let ready = self.views.iter().position(|(known, _)| known == view);
        let latest = if let Some(ready) = ready.and_then(|index| self.views.remove(index)) {
            ready
        } else {
            let lanes = arrange(&self.store, &references, &self.paths, view)?;
            (view.clone(), lanes)
        };
        self.views.push_front(latest);
        self.views.truncate(KEPT_VIEWS);
        self.latest_view()
    }

    /// Ultima vista disposta con [`Self::view`].
    pub(super) fn latest_view(&self) -> Result<(&CommitStore, &Lanes), NotYet> {
        let (_, lanes) = self.views.front().ok_or(NotYet::Reading)?;
        Ok((&self.store, lanes))
    }
}

/// Commit da cui si raggiunge tutta la storia.
pub(super) fn tips(references: &References) -> Vec<CommitId> {
    let mut tips: Vec<_> = references
        .branches
        .iter()
        .map(|branch| branch.commit)
        .chain(
            references
                .remote_branches
                .iter()
                .map(|branch| branch.commit),
        )
        .chain(references.tags.iter().map(|tag| tag.commit))
        .chain(references.stashes.iter().map(|stash| stash.base))
        .chain(references.head.commit())
        .collect();
    tips.sort_unstable();
    tips.dedup();
    tips
}

/// Righe che compaiono durante la prima lettura.
#[derive(Debug)]
struct Appearing {
    lanes: Lanes,
    /// Prossimo commit della storia del branch corrente.
    next_trunk: Option<CommitId>,
    /// Modifiche messe da parte ancora da inserire, dalla più recente.
    stashes: VecDeque<Position>,
}

impl Appearing {
    fn new(store: &CommitStore, references: &References) -> Self {
        let next_trunk = references.head.commit();
        let stashes = references.stashes.iter();
        Self {
            lanes: Lanes::new(next_trunk.is_some()),
            next_trunk,
            stashes: stashes
                .filter_map(|stash| store.find(stash.commit))
                .collect(),
        }
    }

    fn add(
        &mut self,
        store: &CommitStore,
        position: Position,
        id: CommitId,
        first_parent: Option<CommitId>,
    ) {
        let time = |position| store.get(position).map(|commit| commit.committed_at);
        while let Some(stash) = self.stashes.front().copied()
            && time(stash) >= time(position)
        {
            self.stashes.pop_front();
            self.place(store, stash, false);
        }
        let is_trunk = self.next_trunk == Some(id);
        if is_trunk {
            self.next_trunk = first_parent;
        }
        self.place(store, position, is_trunk);
    }

    fn place(&mut self, store: &CommitStore, position: Position, is_trunk: bool) {
        let Some(commit) = store.get(position) else {
            return;
        };
        // I genitori non sono ancora arrivati, ma arriveranno: la linea parte lo stesso.
        let links: Vec<_> = commit.parents.iter().copied().map(direct).collect();
        self.lanes.push(LaneCommit {
            position,
            links: &links,
            is_trunk,
            style: style_of(commit.kind),
        });
    }
}

pub(super) fn direct(target: Position) -> Link {
    Link {
        target,
        is_direct: true,
    }
}

pub(super) fn style_of(kind: CommitKind) -> EdgeStyle {
    match kind {
        CommitKind::Ordinary => EdgeStyle::Solid,
        CommitKind::Stash => EdgeStyle::Dashed,
    }
}
