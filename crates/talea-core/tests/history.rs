//! Proprietà della storia, provate su grafi casuali.

// Anche le funzioni di appoggio fanno parte del test: se falliscono deve fallire.
#![allow(clippy::unwrap_used)]

use std::collections::HashSet;
use std::sync::Arc;

use proptest::prelude::*;
use talea_core::CommitId;
use talea_core::history::{
    CommitKind, CommitStore, EdgeStyle, LaneCommit, Lanes, Link, LoggedCommit, Position,
    PositionSet, TRUNK_COLOR, distance, keep_only, newest_first, reachable,
};

/// Commit descritto da quanto prima di lui stanno i genitori e da quanto è sbagliato il suo
/// orologio.
type Sketch = (Vec<usize>, i64);

fn histories() -> impl Strategy<Value = Vec<Sketch>> {
    let parents = prop_oneof![
        6 => prop::collection::vec(1..4_usize, 1),
        3 => prop::collection::vec(1..9_usize, 2),
        1 => prop::collection::vec(1..12_usize, 0..5),
    ];
    let clock_error = prop_oneof![9 => Just(0), 1 => -400..400_i64];
    prop::collection::vec((parents, clock_error), 1..60)
}

fn id(number: usize) -> CommitId {
    CommitId::parse(&format!("{number:040x}")).unwrap()
}

/// Storia in cui un innesto può rendere un commit antenato di sé stesso: i genitori sono qualsiasi.
fn tangled() -> impl Strategy<Value = Vec<Vec<usize>>> {
    prop::collection::vec(prop::collection::vec(0..30_usize, 0..4), 1..30)
}

/// Storia in memoria e i suoi commit, dal più vecchio al più recente.
fn build(sketch: &[Sketch]) -> (CommitStore, Vec<Position>) {
    let mut store = CommitStore::default();
    let commits = sketch
        .iter()
        .enumerate()
        .map(|(number, (distances, clock_error))| {
            let mut parents: Vec<_> = distances
                .iter()
                .filter_map(|distance| number.checked_sub(*distance))
                .collect();
            parents.dedup();
            store.insert(LoggedCommit {
                id: id(number),
                parents: parents.into_iter().map(id).collect(),
                author: Arc::default(),
                committed_at: i64::try_from(number).unwrap() * 100 + clock_error,
                subject: format!("Commit {number}").into(),
                kind: CommitKind::Ordinary,
            })
        });
    let positions = commits.collect();
    (store, positions)
}

/// Commit senza figli: i punti da cui si vede tutta la storia.
fn tips(store: &CommitStore, positions: &[Position]) -> Vec<Position> {
    let with_children: HashSet<_> = positions
        .iter()
        .flat_map(|position| store.parents(*position))
        .collect();
    let mut tips = positions.to_vec();
    tips.retain(|position| !with_children.contains(position));
    tips
}

fn trunk_of(store: &CommitStore, head: Position) -> PositionSet {
    let mut trunk = PositionSet::empty(store);
    let mut next = Some(head);
    while let Some(position) = next
        && trunk.insert(position)
    {
        next = store.parents(position).next();
    }
    trunk
}

fn arrange(store: &CommitStore, ordered: &[Position], head: Position) -> Lanes {
    let trunk = trunk_of(store, head);
    let mut lanes = Lanes::new(true);
    for position in ordered.iter().copied() {
        let links: Vec<_> = store
            .parents(position)
            .map(|target| Link {
                target,
                is_direct: true,
            })
            .collect();
        lanes.push(LaneCommit {
            position,
            links: &links,
            is_trunk: trunk.contains(position),
            style: EdgeStyle::Solid,
        });
    }
    lanes
}

/// Corsie raggiunte seguendo le linee che escono dal nodo di una riga.
fn follow(lanes: &Lanes, from_row: usize, to_row: usize) -> HashSet<u32> {
    let mut reached = HashSet::from([lanes.rows()[from_row].lane]);
    for row in &lanes.rows()[from_row..to_row] {
        let edges = lanes.edges_below(row).iter();
        reached = edges
            .filter(|edge| reached.contains(&edge.from))
            .map(|edge| edge.to)
            .collect();
    }
    reached
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn cycles_hide_no_commit(parents in tangled()) {
        let mut store = CommitStore::default();
        let mut positions = Vec::new();
        for (number, parents) in parents.iter().enumerate() {
            positions.push(store.insert(LoggedCommit {
                id: id(number),
                parents: parents.iter().copied().map(id).collect(),
                author: Arc::default(),
                committed_at: 0,
                subject: "Commit".into(),
                kind: CommitKind::Ordinary,
            }));
        }
        let ordered = newest_first(&store, positions.iter().copied());
        prop_assert_eq!(ordered.iter().collect::<HashSet<_>>().len(), positions.len());
        prop_assert_eq!(ordered.len(), positions.len());
        prop_assert_eq!(arrange(&store, &ordered, positions[0]).rows().len(), positions.len());
        prop_assert_eq!(keep_only(&store, &ordered, |_| true).len(), positions.len());
    }
}

proptest! {
    // Un caso che fallisce viene stampato per intero: non serve conservarlo in un file.
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn every_parent_is_below_all_its_children(sketch in histories()) {
        let (store, positions) = build(&sketch);
        let ordered = newest_first(&store, tips(&store, &positions));
        prop_assert_eq!(ordered.len(), positions.len());
        for (row, position) in ordered.iter().enumerate() {
            for parent in store.parents(*position) {
                let parent_row = ordered.iter().position(|other| *other == parent).unwrap();
                prop_assert!(parent_row > row);
            }
        }
    }

    #[test]
    fn every_line_reaches_its_parent(sketch in histories()) {
        let (store, positions) = build(&sketch);
        let tips = tips(&store, &positions);
        let ordered = newest_first(&store, tips.iter().copied());
        let lanes = arrange(&store, &ordered, tips[0]);
        for (row, position) in ordered.iter().enumerate() {
            for parent in store.parents(*position) {
                let parent_row = ordered.iter().position(|other| *other == parent).unwrap();
                let reached = follow(&lanes, row, parent_row);
                prop_assert!(reached.contains(&lanes.rows()[parent_row].lane));
            }
        }
    }

    /// Ogni tratto nasce da un nodo o da un altro tratto, e finisce allo stesso modo: nel grafo non
    /// ci sono linee interrotte, né linee che attraversano il nodo di un altro.
    #[test]
    fn lines_are_never_interrupted(sketch in histories()) {
        let (store, positions) = build(&sketch);
        let tips = tips(&store, &positions);
        let ordered = newest_first(&store, tips.iter().copied());
        let lanes = arrange(&store, &ordered, tips[0]);
        for pair in lanes.rows().windows(2) {
            let (above, below) = (&pair[0], &pair[1]);
            let arriving = lanes.edges_below(above);
            let leaving = lanes.edges_below(below);
            for edge in arriving.iter().filter(|edge| edge.to != below.lane) {
                prop_assert_eq!(edge.from == edge.to || edge.from == above.lane, true);
                prop_assert!(leaving.iter().any(|next| next.from == edge.to));
            }
            for edge in leaving.iter().filter(|edge| edge.from != below.lane) {
                prop_assert!(arriving.iter().any(|previous| previous.to == edge.from));
            }
        }
        let last = lanes.rows().last().unwrap();
        prop_assert!(lanes.edges_below(last).is_empty());
    }

    #[test]
    fn trunk_is_a_straight_line_in_a_lane_of_its_own(sketch in histories()) {
        let (store, positions) = build(&sketch);
        let tips = tips(&store, &positions);
        let ordered = newest_first(&store, tips.iter().copied());
        for head in tips {
            let trunk = trunk_of(&store, head);
            for row in arrange(&store, &ordered, head).rows() {
                prop_assert_eq!(row.lane == 0, trunk.contains(row.position));
                prop_assert_eq!(row.color == TRUNK_COLOR, trunk.contains(row.position));
            }
        }
    }

    #[test]
    fn rows_already_shown_do_not_move(sketch in histories()) {
        let (store, positions) = build(&sketch);
        let tips = tips(&store, &positions);
        let ordered = newest_first(&store, tips.iter().copied());
        let whole = arrange(&store, &ordered, tips[0]);
        let beginning = arrange(&store, &ordered[..ordered.len().div_ceil(2)], tips[0]);
        for (early, late) in beginning.rows().iter().zip(whole.rows()) {
            prop_assert_eq!((early.position, early.lane, early.color), (late.position, late.lane, late.color));
        }
    }

    #[test]
    fn commits_left_out_are_replaced_by_the_nearest_ancestor(sketch in histories(), kept in prop::collection::vec(any::<bool>(), 60)) {
        let (store, positions) = build(&sketch);
        let ordered = newest_first(&store, tips(&store, &positions));
        let is_kept = |position: Position| kept[positions.iter().position(|other| *other == position).unwrap()];
        let narrowed = keep_only(&store, &ordered, is_kept);
        prop_assert_eq!(narrowed.len(), ordered.iter().filter(|position| is_kept(**position)).count());
        for (position, link) in narrowed {
            let has_kept_ancestor = store.parents(position).any(|parent| {
                let ancestors = reachable(&store, [parent]);
                positions.iter().any(|other| is_kept(*other) && ancestors.contains(*other))
            });
            prop_assert_eq!(link.is_some(), has_kept_ancestor);
            if let Some(link) = link {
                prop_assert!(is_kept(link.target));
                prop_assert!(reachable(&store, [position]).contains(link.target));
                prop_assert_eq!(link.is_direct, store.parents(position).any(|parent| parent == link.target));
            }
        }
    }
}

/// Migliaia di branch abbandonati non devono lasciare una linea ciascuno in ogni riga.
#[test]
fn only_the_lines_that_can_be_seen_are_kept() {
    let sketch: Vec<Sketch> = (0..500).map(|number| (vec![number], 0)).collect();
    let (store, positions) = build(&sketch);
    let ordered = newest_first(&store, positions.iter().copied());
    let lanes = arrange(&store, &ordered, positions[499]);
    let most = lanes.rows().iter().map(|row| lanes.edges_below(row).len());
    assert!(most.max().unwrap() <= 65);
    assert_eq!(lanes.rows()[498].lane, 498);
}

#[test]
fn distance_counts_the_commits_on_each_side() {
    // 0 ── 1 ── 2 ── 3    e    1 ── 4
    let (store, positions) = build(&[
        (vec![], 0),
        (vec![1], 0),
        (vec![1], 0),
        (vec![1], 0),
        (vec![3], 0),
    ]);
    let between = |branch: usize, upstream: usize| {
        let distance = distance(&store, positions[branch], positions[upstream]);
        (distance.ahead, distance.behind)
    };
    assert_eq!(between(3, 4), (2, 1));
    assert_eq!(between(4, 3), (1, 2));
    assert_eq!(between(3, 1), (2, 0));
    assert_eq!(between(3, 3), (0, 0));
}

/// In un clone con la storia tagliata il primo commit nomina un genitore che non arriva mai.
#[test]
fn a_parent_that_was_never_read_is_ignored() {
    let mut store = CommitStore::default();
    let position = store.insert(LoggedCommit {
        id: id(1),
        parents: vec![id(0)],
        author: Arc::default(),
        committed_at: 0,
        subject: "Oldest known commit".into(),
        kind: CommitKind::Ordinary,
    });
    assert_eq!(store.find(id(0)), None);
    assert_eq!(newest_first(&store, [position]), [position]);
}
