//! Modi di guardare la stessa storia.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::history::{
    CommitKind, CommitStore, LaneCommit, Lanes, Position, PositionSet, keep_only, newest_first,
    reachable,
};
use talea_core::{CommitId, References};

use super::loaded::{NotYet, direct, style_of};
use super::paths::SearchedPaths;
use super::query::HistoryQuery;

/// Quali commit mostrare. Senza indicazioni si vede tutto.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct HistoryView {
    /// Branch nascosti, con il nome completo: per esempio `refs/heads/main`.
    pub hidden: BTreeSet<String>,
    /// Branch da vedere da solo, con il nome completo.
    pub isolated: Option<String>,
    /// Restano solo i commit che corrispondono, collegati all'antenato più vicino.
    pub only: Option<HistoryQuery>,
}

/// Branch locali e remoti con il nome completo, quello usato nelle viste.
pub fn named_branches(references: &References) -> impl Iterator<Item = (String, CommitId)> {
    let local = references.branches.iter();
    let local = local.map(|branch| (format!("refs/heads/{}", branch.name), branch.commit));
    let remote = references.remote_branches.iter();
    local.chain(remote.map(|branch| {
        let name = format!("refs/remotes/{}/{}", branch.remote, branch.name);
        (name, branch.commit)
    }))
}

/// Commit da mostrare, dal più recente, prima di applicare la ricerca.
pub fn visible_commits(
    store: &CommitStore,
    references: &References,
    view: &HistoryView,
) -> Vec<Position> {
    let find = |commit: &CommitId| store.find(*commit);
    let branches = || named_branches(references);
    if let Some(isolated) = &view.isolated {
        let commits = branches().filter(|(name, _)| name == isolated);
        return newest_first(store, commits.filter_map(|(_, commit)| find(&commit)));
    }
    let is_hidden = |name: &str| view.hidden.contains(name);
    let hidden = branches().filter(|(name, _)| is_hidden(name));
    let hidden = reachable(store, hidden.filter_map(|(_, commit)| find(&commit)));
    let shown = branches().filter(|(name, _)| !is_hidden(name));
    // Un tag su un branch nascosto non deve tenerlo in vista.
    let tags = references.tags.iter().filter_map(|tag| find(&tag.commit));
    let mut starts: Vec<_> = shown
        .filter_map(|(_, commit)| find(&commit))
        .chain(references.head.commit().and_then(|head| find(&head)))
        .chain(tags.filter(|tag| !hidden.contains(*tag)))
        .collect();
    let visible = reachable(store, starts.iter().copied());
    let stashes = references.stashes.iter();
    let stashes = stashes.filter(|stash| {
        let base = find(&stash.base);
        // Con i branch nascosti seguono la sorte del commit da cui sono nate.
        view.hidden.is_empty() || base.is_some_and(|base| visible.contains(base))
    });
    starts.extend(stashes.filter_map(|stash| find(&stash.commit)));
    newest_first(store, starts)
}

/// Dispone nel grafo i commit di una vista.
pub fn arrange(
    store: &CommitStore,
    references: &References,
    paths: &SearchedPaths,
    view: &HistoryView,
) -> Result<Lanes, NotYet> {
    let trunk = trunk_of(store, references);
    let visible = visible_commits(store, references, view);
    let rows: Vec<_> = match &view.only {
        None => visible
            .into_iter()
            .map(|position| {
                let links: Vec<_> = store.parents(position).map(direct).collect();
                (position, links)
            })
            .collect(),
        Some(query) => {
            let matcher = query.matcher(paths)?;
            keep_only(store, &visible, |position| matcher.accepts(store, position))
                .into_iter()
                .map(|(position, link)| (position, Vec::from_iter(link)))
                .collect()
        }
    };
    let has_trunk = rows.iter().any(|(position, _)| trunk.contains(*position));
    let mut lanes = Lanes::new(has_trunk);
    for (position, links) in &rows {
        let kind = store.get(*position).map(|commit| commit.kind);
        lanes.push(LaneCommit {
            position: *position,
            links,
            is_trunk: trunk.contains(*position),
            style: style_of(kind.unwrap_or(CommitKind::Ordinary)),
        });
    }
    Ok(lanes)
}

/// Storia del branch corrente, seguendo solo il primo genitore.
fn trunk_of(store: &CommitStore, references: &References) -> PositionSet {
    let mut trunk = PositionSet::empty(store);
    let mut next = references.head.commit().and_then(|head| store.find(head));
    // Un innesto può rendere un commit antenato di sé stesso: al secondo passaggio ci si ferma.
    while let Some(position) = next
        && trunk.insert(position)
    {
        next = store.parents(position).next();
    }
    trunk
}
