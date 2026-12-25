//! Corsie del grafo.

use std::ops::Range;

use schemars::JsonSchema;
use serde::Serialize;

use super::commit_store::Position;

/// Colore riservato alla storia del branch corrente. Gli altri vanno da 1 a [`BRANCH_COLORS`].
pub const TRUNK_COLOR: u8 = 0;
const BRANCH_COLORS: u8 = 5;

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
    open: Vec<Option<OpenLane>>,
    /// Riga in cui ogni colore è stato assegnato l'ultima volta.
    last_uses: [usize; BRANCH_COLORS as usize],
    /// Quante righe hanno bisogno di 1, 2, 3… corsie.
    widths: Vec<usize>,
}

/// Linea che scende in attesa di incontrare il suo commit.
#[derive(Debug, Clone, Copy)]
struct OpenLane {
    target: Position,
    color: u8,
    style: EdgeStyle,
}

impl Lanes {
    /// `has_trunk` dice se fra i commit c'è la storia del branch corrente.
    pub fn new(has_trunk: bool) -> Self {
        Self {
            has_trunk,
            rows: Vec::new(),
            edges: Vec::new(),
            open: Vec::new(),
            last_uses: [0; BRANCH_COLORS as usize],
            widths: Vec::new(),
        }
    }

    pub fn push(&mut self, commit: LaneCommit<'_>) {
        let waiting = self.lanes_waiting_for(commit.position);
        let (lane, color) = self.place(&commit, &waiting);
        self.finish_lines(&waiting, lane);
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

    fn lanes_waiting_for(&self, position: Position) -> Vec<usize> {
        let lanes = self.open.iter().enumerate();
        lanes
            .filter(|(_, lane)| lane.is_some_and(|lane| lane.target == position))
            .map(|(index, _)| index)
            .collect()
    }

    /// Corsia e colore del commit: quelli della prima linea che lo aspettava, o nuovi.
    fn place(&mut self, commit: &LaneCommit<'_>, waiting: &[usize]) -> (usize, u8) {
        if commit.is_trunk {
            return (0, TRUNK_COLOR);
        }
        let own = waiting
            .iter()
            .copied()
            .find(|lane| self.is_free_for_branches(*lane));
        match own.and_then(|lane| self.open[lane].map(|line| (lane, line.color))) {
            Some(place) => place,
            None => (self.free_lane(), self.new_color()),
        }
    }

    fn is_free_for_branches(&self, lane: usize) -> bool {
        lane > 0 || !self.has_trunk
    }

    fn free_lane(&self) -> usize {
        let first = usize::from(self.has_trunk);
        let closed = self.open.iter().skip(first).position(Option::is_none);
        closed.map_or(self.open.len().max(first), |index| first + index)
    }

    /// Un colore che nessuna linea aperta sta usando; se sono tutti usati, quello assegnato da più
    /// tempo.
    fn new_color(&mut self) -> u8 {
        let is_used = |color: u8| self.open.iter().flatten().any(|lane| lane.color == color);
        let color = (1..=BRANCH_COLORS)
            .min_by_key(|color| (is_used(*color), self.last_uses[usize::from(*color - 1)]))
            .unwrap_or(1);
        self.last_uses[usize::from(color - 1)] = self.rows.len() + 1;
        color
    }

    /// Porta al commit le linee che lo aspettavano e libera le loro corsie.
    fn finish_lines(&mut self, waiting: &[usize], lane: usize) {
        if let Some(previous) = self.rows.last() {
            for edge in &mut self.edges[previous.edges.clone()] {
                if waiting.iter().any(|index| number(*index) == edge.to) {
                    edge.to = number(lane);
                }
            }
        }
        for index in waiting {
            self.open[*index] = None;
        }
    }

    /// Prosegue le linee che passano accanto al commit.
    fn continue_lines(&mut self) {
        let lanes = self.open.iter().enumerate();
        let passing = lanes.filter_map(|(index, lane)| {
            lane.map(|lane| Edge {
                from: number(index),
                to: number(index),
                color: lane.color,
                style: lane.style,
            })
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
            let (to, color) = if order == 0 {
                self.open_lane(
                    lane,
                    OpenLane {
                        target,
                        color,
                        style,
                    },
                )
            } else if let Some(existing) = self.line_towards(target) {
                existing
            } else {
                let color = self.new_color();
                self.open_lane(
                    self.free_lane(),
                    OpenLane {
                        target,
                        color,
                        style,
                    },
                )
            };
            self.edges.push(Edge {
                from: number(lane),
                to: number(to),
                color,
                style,
            });
        }
    }

    fn open_lane(&mut self, index: usize, lane: OpenLane) -> (usize, u8) {
        if self.open.len() <= index {
            self.open.resize(index + 1, None);
        }
        self.open[index] = Some(lane);
        (index, lane.color)
    }

    fn line_towards(&self, target: Position) -> Option<(usize, u8)> {
        let mut lanes = self.open.iter().enumerate();
        lanes.find_map(|(index, lane)| {
            lane.filter(|lane| lane.target == target)
                .map(|lane| (index, lane.color))
        })
    }

    fn count_width(&mut self, lane: usize) {
        let last_open = self.open.iter().rposition(Option::is_some);
        let width = 1 + last_open.unwrap_or(0).max(lane);
        if self.widths.len() < width {
            self.widths.resize(width, 0);
        }
        self.widths[width - 1] += 1;
    }
}

fn number(lane: usize) -> u32 {
    u32::try_from(lane).unwrap_or(u32::MAX)
}
