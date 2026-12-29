//! Storia di un repository: commit letti, loro ordine e disposizione nel grafo.
//!
//! Sono solo calcoli su dati già in memoria. Da git arrivano i commit, un livello più in basso.

mod commit_store;
mod lanes;
mod narrow;
mod open_lanes;
mod order;
mod reach;

pub use commit_store::{Author, CommitKind, CommitStore, LoggedCommit, Position, StoredCommit};
pub use lanes::{Edge, EdgeStyle, LaneCommit, LaneRow, Lanes, Link};
pub use narrow::keep_only;
pub use open_lanes::TRUNK_COLOR;
pub use order::newest_first;
pub use reach::{Distance, PositionSet, distance, reachable};
