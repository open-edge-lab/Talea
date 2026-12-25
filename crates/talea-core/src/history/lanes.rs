//! Corsie del grafo.

use std::ops::Range;

use schemars::JsonSchema;
use serde::Serialize;

use super::commit_store::Position;
use super::open_lanes::{OpenLane, OpenLanes, TRUNK_COLOR};

/// Corsie di cui si conservano le linee: più di quante l'interfaccia riesca a mostrarne.
///
/// Senza un limite, migliaia di branch abbandonati lascerebbero una linea ciascuno in ogni riga.
const DRAWN_LANES: usize = 64;

/// Collegamento di un commit verso un antenato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    pub target: Position,
    /// Falso se fra i due ci sono commit che non vengono mostrati.
    pub is_direct: bool,
}

/// Commit da disporre nella prossima riga.
#[derive(Debug, Clone, Copy)]
pub struct LaneCommit<'a> {
    pub position: Position,
    pub links: &'a [Link],
    /// Appartiene alla storia del branch corrente, seguendo solo il primo genitore.
    pub is_trunk: bool,
    pub style: EdgeStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EdgeStyle {
    Solid,
    /// Salta dei commit, oppure non fa parte della storia di un branch.
    Dashed,
}

/// Tratto di linea fra una riga e la successiva.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Edge {
    pub from: u32,
    pub to: u32,
    pub color: u8,
    pub style: EdgeStyle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneRow {
    pub position: Position,
    pub lane: u32,
    pub color: u8,
    edges: Range<usize>,
}

/// Disposizione dei commit in corsie, una riga alla volta dalla più recente.
///
/// Le righe già disposte non cambiano quando ne arrivano altre, tranne l'arrivo dell'ultimo tratto:
/// la storia può quindi comparire mentre viene ancora letta. La prima corsia è del branch corrente,
/// così la sua storia resta una linea dritta.
#[derive(Debug)]
pub struct Lanes {
    has_trunk: bool,
    rows: Vec<LaneRow>,
    edges: Vec<Edge>,
    open: OpenLanes,
    /// Quante righe hanno bisogno di 1, 2, 3… corsie.
    widths: Vec<usize>,
}

impl Lanes {
    /// `has_trunk` dice se fra i commit c'è la storia del branch corrente.
    pub fn new(has_trunk: bool) -> Self {
        Self {
            has_trunk,
            rows: Vec::new(),
            edges: Vec::new(),
            open: OpenLanes::default(),
            widths: Vec::new(),
        }
    }

    pub fn push(&mut self, commit: LaneCommit<'_>) {
        let (lane, color) = self.place(&commit);
        self.finish_lines(commit.position, lane);
        let first_edge = self.edges.len();
        self.continue_lines();
        self.start_lines(&commit, lane, color);
        self.count_width(lane);
        self.rows.push(LaneRow {
            position: commit.position,
            lane: number(lane),
            color,
            edges: first_edge..self.edges.len(),
        });
    }

    pub fn rows(&self) -> &[LaneRow] {
        &self.rows
    }

    /// Tratti che partono da una riga e scendono alla successiva.
    pub fn edges_below(&self, row: &LaneRow) -> &[Edge] {
        &self.edges[row.edges.clone()]
    }

    /// Corsie che bastano a 19 righe su 20: poche righe affollate non devono togliere spazio ai
    /// testi di tutte le altre.
    pub fn typical_width(&self) -> usize {
        let enough = self.rows.len() - self.rows.len() / 20;
        let mut covered = 0;
        let fitting = self.widths.iter().position(|rows| {
            covered += rows;
            covered >= enough
        });
        fitting.map_or(1, |index| index + 1)
    }

    /// Corsia e colore del commit: quelli della prima linea che lo aspettava, o nuovi.
    fn place(&mut self, commit: &LaneCommit<'_>) -> (usize, u8) {
        if commit.is_trunk {
            return (0, TRUNK_COLOR);
        }
        self.line_towards(commit.position, self.first_free())
            .unwrap_or_else(|| self.new_place())
    }

    /// La prima corsia può essere riservata al branch corrente.
    fn first_free(&self) -> usize {
        usize::from(self.has_trunk)
    }

    /// Corsia libera e colore per una linea nuova.
    fn new_place(&mut self) -> (usize, u8) {
        (
            self.open.free_from(self.first_free()),
            self.open.new_color(),
        )
    }

    /// Prima linea che aspetta un commit, fra le corsie a partire da `first`.
    fn line_towards(&self, target: Position, first: usize) -> Option<(usize, u8)> {
        let mut waiting = self.open.towards(target).iter().copied();
        let lane = waiting.find(|lane| *lane >= first)?;
        Some((lane, self.open.get(lane)?.color))
    }

    /// Porta al commit le linee che lo aspettavano e libera le loro corsie.
    fn finish_lines(&mut self, position: Position, lane: usize) {
        let waiting = self.open.towards(position);
        if let Some(previous) = self.rows.last() {
            for edge in &mut self.edges[previous.edges.clone()] {
                if waiting.binary_search(&(edge.to as usize)).is_ok() {
                    edge.to = number(lane);
                }
            }
        }
        self.open.close(position);
    }

    /// Prosegue le linee che passano accanto al commit.
    fn continue_lines(&mut self) {
        let passing = self.open.first(DRAWN_LANES).map(|(index, lane)| Edge {
            from: number(index),
            to: number(index),
            color: lane.color,
            style: lane.style,
        });
        self.edges.extend(passing);
    }

    /// Fa uscire dal commit una linea verso ogni genitore.
    fn start_lines(&mut self, commit: &LaneCommit<'_>, lane: usize, color: u8) {
        for (order, link) in commit.links.iter().enumerate() {
            let target = link.target;
            let style = if link.is_direct {
                commit.style
            } else {
                EdgeStyle::Dashed
            };
            // Il primo genitore continua la linea del commit. Gli altri si uniscono a una linea
            // che va già lì, oppure ne aprono una.
            let joined = (order > 0).then(|| self.line_towards(target, 0)).flatten();
            let (to, color) = joined.unwrap_or_else(|| {
                let (to, color) = if order == 0 {
                    (lane, color)
                } else {
                    self.new_place()
                };
                let opened = OpenLane {
                    target,
                    color,
                    style,
                };
                self.open.open(to, opened);
                (to, color)
            });
            if lane < DRAWN_LANES || to < DRAWN_LANES {
                self.edges.push(Edge {
                    from: number(lane),
                    to: number(to),
                    color,
                    style,
                });
            }
        }
    }

    fn count_width(&mut self, lane: usize) {
        let width = self.open.width().max(lane + 1);
        if self.widths.len() < width {
            self.widths.resize(width, 0);
        }
        self.widths[width - 1] += 1;
    }
}

fn number(lane: usize) -> u32 {
    u32::try_from(lane).unwrap_or(u32::MAX)
}
