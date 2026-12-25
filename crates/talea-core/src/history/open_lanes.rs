//! Linee che scendono in attesa di incontrare il loro commit.
//!
//! Una storia può averne migliaia aperte insieme, una per ogni branch abbandonato: ogni ricerca deve
//! quindi costare poco anche allora.

use std::collections::{BTreeSet, HashMap};

use smallvec::SmallVec;

use super::commit_store::Position;
use super::lanes::EdgeStyle;

/// Colore riservato alla storia del branch corrente. Gli altri vanno da 1 a [`BRANCH_COLORS`].
pub const TRUNK_COLOR: u8 = 0;
const BRANCH_COLORS: u8 = 5;

#[derive(Debug, Clone, Copy)]
pub struct OpenLane {
    pub target: Position,
    pub color: u8,
    pub style: EdgeStyle,
}

#[derive(Debug, Default)]
pub struct OpenLanes {
    /// L'ultima è sempre aperta.
    lanes: Vec<Option<OpenLane>>,
    /// Corsie libere fra quelle aperte.
    closed: BTreeSet<usize>,
    /// Corsie che aspettano ogni commit, da sinistra.
    waiting: HashMap<Position, SmallVec<[usize; 2]>>,
    colors: [ColorUse; BRANCH_COLORS as usize],
}

#[derive(Debug, Default, Clone, Copy)]
struct ColorUse {
    /// Linee aperte con questo colore.
    open: usize,
    /// Quando è stato assegnato l'ultima volta, contando le assegnazioni.
    last: usize,
}

impl OpenLanes {
    /// Corsie occupate, contando quelle libere in mezzo.
    pub fn width(&self) -> usize {
        self.lanes.len()
    }

    pub fn get(&self, lane: usize) -> Option<OpenLane> {
        self.lanes.get(lane).copied().flatten()
    }

    /// Linee aperte nelle prime `limit` corsie, da sinistra.
    pub fn first(&self, limit: usize) -> impl Iterator<Item = (usize, OpenLane)> + '_ {
        let lanes = self.lanes.iter().take(limit).enumerate();
        lanes.filter_map(|(index, lane)| lane.map(|lane| (index, lane)))
    }

    /// Corsie che aspettano un commit, da sinistra.
    pub fn towards(&self, target: Position) -> &[usize] {
        self.waiting.get(&target).map_or(&[], SmallVec::as_slice)
    }

    /// Prima corsia libera a partire da `first`.
    pub fn free_from(&self, first: usize) -> usize {
        let closed = self.closed.range(first..).next().copied();
        closed.unwrap_or_else(|| self.lanes.len().max(first))
    }

    /// Un colore che nessuna linea aperta sta usando; se sono tutti usati, quello assegnato da più
    /// tempo.
    pub fn new_color(&mut self) -> u8 {
        let newest = self.colors.iter().map(|color| color.last).max();
        let choices = (1..=BRANCH_COLORS).zip(&mut self.colors);
        let best = choices.min_by_key(|(_, color)| (color.open > 0, color.last));
        best.map_or(1, |(number, color)| {
            color.last = newest.unwrap_or_default() + 1;
            number
        })
    }

    /// Apre una linea in una corsia. Se era occupata, la linea di prima si interrompe: succede solo
    /// nelle storie con un ciclo.
    pub fn open(&mut self, index: usize, lane: OpenLane) {
        if let Some(previous) = self.get(index) {
            self.free(index);
            if let Some(waiting) = self.waiting.get_mut(&previous.target) {
                waiting.retain(|other| *other != index);
            }
        }
        if self.lanes.len() <= index {
            self.closed.extend(self.lanes.len()..index);
            self.lanes.resize(index + 1, None);
        }
        self.closed.remove(&index);
        self.lanes[index] = Some(lane);
        let waiting = self.waiting.entry(lane.target).or_default();
        let place = waiting.partition_point(|other| *other < index);
        waiting.insert(place, index);
        if let Some(color) = self.color_use(lane.color) {
            color.open += 1;
        }
    }

    /// Chiude tutte le linee che aspettavano un commit.
    pub fn close(&mut self, target: Position) {
        for index in self.waiting.remove(&target).unwrap_or_default() {
            self.free(index);
        }
        while let Some(None) = self.lanes.last() {
            self.lanes.pop();
            self.closed.remove(&self.lanes.len());
        }
    }

    fn free(&mut self, index: usize) {
        if let Some(lane) = self.lanes[index].take() {
            self.closed.insert(index);
            if let Some(color) = self.color_use(lane.color) {
                color.open -= 1;
            }
        }
    }

    fn color_use(&mut self, color: u8) -> Option<&mut ColorUse> {
        // La storia del branch corrente ha un colore suo, che non si assegna ad altri.
        let index = usize::from(color).checked_sub(1)?;
        self.colors.get_mut(index)
    }
}
