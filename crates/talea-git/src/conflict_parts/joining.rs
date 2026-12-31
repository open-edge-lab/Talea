//! Unione di due versioni riga per riga: come la fa git, ma ricordando da chi viene ogni riga.

use std::ops::Range;

use talea_core::ConflictSide;

use super::changes::Change;

/// Quante righe uguali in mezzo a uno scontro non bastano a dividerlo in due: è il numero di git.
const TOO_FEW: usize = 3;

/// Le righe delle due versioni, e quante ne ha quella da cui vengono. Senza, sono state aggiunte tutte e due.
#[derive(Debug, Clone, Copy)]
pub struct Texts<'a> {
    pub ours: &'a [&'a [u8]],
    pub theirs: &'a [&'a [u8]],
    pub base: Option<usize>,
}

/// Che cosa è cambiato dalla versione di partenza a ognuna delle due, e dalla nostra alla loro.
#[derive(Debug, Clone, Default)]
pub struct Changes {
    pub ours: Vec<Change>,
    pub theirs: Vec<Change>,
    pub between: Vec<Change>,
}

/// Un pezzo di file, con le righe che occupa in ogni versione.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Le stesse righe si trovano anche nella loro.
    Same { ours: Range<usize> },
    Joined {
        from: ConflictSide,
        ours: Range<usize>,
        theirs: Range<usize>,
    },
    Clash {
        ours: Range<usize>,
        theirs: Range<usize>,
        base: Option<Range<usize>>,
    },
}

pub fn join(texts: Texts<'_>, changes: &Changes) -> Vec<Piece> {
    let mut joining = Joining {
        texts,
        between: &changes.between,
        pieces: Vec::new(),
    };
    if texts.base.is_none() {
        joining.clash(0..texts.ours.len(), 0..texts.theirs.len(), None);
        return joining.pieces;
    }
    let mut ours = Follower::of(&changes.ours);
    let mut theirs = Follower::of(&changes.theirs);
    let mut at = 0;
    while let Some(start) = ours
        .next_start()
        .into_iter()
        .chain(theirs.next_start())
        .min()
    {
        joining.same(ours.place_of(at)..ours.place_of(start));
        let from = (ours.place_of(start), theirs.place_of(start));
        (ours.has_changed, theirs.has_changed) = (false, false);
        let mut end = start;
        // Due cambiamenti che si toccano sono uno solo, anche se nessuna riga è la stessa: così fa git.
        while ours.follow(&mut end) | theirs.follow(&mut end) {}
        let in_ours = from.0..ours.place_of(end);
        let in_theirs = from.1..theirs.place_of(end);
        match (ours.has_changed, theirs.has_changed) {
            (true, true) => joining.clash(in_ours, in_theirs, Some(start..end)),
            (has_ours, _) => joining.pieces.push(Piece::Joined {
                from: if has_ours {
                    ConflictSide::Ours
                } else {
                    ConflictSide::Theirs
                },
                ours: in_ours,
                theirs: in_theirs,
            }),
        }
        at = end;
    }
    joining.same(ours.place_of(at)..texts.ours.len());
    joining.pieces
}

/// Dove ci si trova in una versione, mentre si scorre quella di partenza.
struct Follower<'a> {
    left: &'a [Change],
    added: usize,
    removed: usize,
    /// Vero se nel tratto che si sta guardando ha cambiato qualcosa.
    has_changed: bool,
}

impl<'a> Follower<'a> {
    fn of(changes: &'a [Change]) -> Self {
        Self {
            left: changes,
            added: 0,
            removed: 0,
            has_changed: false,
        }
    }

    fn next_start(&self) -> Option<usize> {
        self.left.first().map(|change| change.before.start)
    }

    /// Dove si trova una riga di quella di partenza, se dopo l'ultimo cambiamento seguito non è cambiato altro.
    fn place_of(&self, line: usize) -> usize {
        line + self.added - self.removed
    }

    /// Fa propri i cambiamenti che toccano ciò che finisce in `end`, e lo allunga. Falso se non ce ne sono.
    fn follow(&mut self, end: &mut usize) -> bool {
        let mut is_longer = false;
        while let Some((change, left)) = self.left.split_first()
            && change.before.start <= *end
        {
            *end = (*end).max(change.before.end);
            self.added += change.after.len();
            self.removed += change.before.len();
            self.left = left;
            is_longer = true;
        }
        self.has_changed |= is_longer;
        is_longer
    }
}

struct Joining<'a> {
    texts: Texts<'a>,
    between: &'a [Change],
    pieces: Vec<Piece>,
}

impl Joining<'_> {
    fn same(&mut self, ours: Range<usize>) {
        if ours.is_empty() {
            return;
        }
        match self.pieces.last_mut() {
            Some(Piece::Same { ours: last }) => last.end = ours.end,
            _ => self.pieces.push(Piece::Same { ours }),
        }
    }

    /// Ciò che hanno scritto uguale non si sceglie: resta in mezzo solo quello su cui non sono d'accordo.
    fn clash(&mut self, ours: Range<usize>, theirs: Range<usize>, base: Option<Range<usize>>) {
        let one = &self.texts.ours[ours.clone()];
        let other = &self.texts.theirs[theirs.clone()];
        let before = count_equal(one.iter().zip(other));
        let rest = one[before..].iter().rev().zip(other[before..].iter().rev());
        let after = count_equal(rest);
        let inner_ours = ours.start + before..ours.end - after;
        let inner_theirs = theirs.start + before..theirs.end - after;
        self.same(ours.start..inner_ours.start);
        let shared = self.shared_inside(&inner_ours, &inner_theirs);
        // Diviso, non si sa più quali righe di prima vanno con quale pezzo.
        let base = base.filter(|_| shared.is_empty());
        let (mut ours_at, mut theirs_at) = (inner_ours.start, inner_theirs.start);
        for (in_ours, in_theirs) in shared {
            self.choice(ours_at..in_ours.start, theirs_at..in_theirs.start, None);
            (ours_at, theirs_at) = (in_ours.end, in_theirs.end);
            self.same(in_ours);
        }
        self.choice(ours_at..inner_ours.end, theirs_at..inner_theirs.end, base);
        self.same(inner_ours.end..ours.end);
    }

    fn choice(&mut self, ours: Range<usize>, theirs: Range<usize>, base: Option<Range<usize>>) {
        if !ours.is_empty() || !theirs.is_empty() {
            self.pieces.push(Piece::Clash { ours, theirs, base });
        }
    }

    /// Tratti uguali dentro questi due, abbastanza lunghi da dividere uno scontro.
    fn shared_inside(
        &self,
        ours: &Range<usize>,
        theirs: &Range<usize>,
    ) -> Vec<(Range<usize>, Range<usize>)> {
        let end = Change {
            before: self.texts.ours.len()..self.texts.ours.len(),
            after: self.texts.theirs.len()..self.texts.theirs.len(),
        };
        // Gli scontri possono essere migliaia: non si riparte ogni volta dall'inizio.
        let earlier = |change: &Change| change.before.end <= ours.start;
        let first = self.between.partition_point(earlier);
        let previous = first.checked_sub(1).map(|index| &self.between[index]);
        let mut at = previous.map_or((0, 0), |change| (change.before.end, change.after.end));
        let mut shared = Vec::new();
        for change in self.between[first..].iter().chain([&end]) {
            let skipped = ours.start.saturating_sub(at.0);
            let skipped = skipped.max(theirs.start.saturating_sub(at.1));
            let excess = change.before.start.saturating_sub(ours.end);
            let excess = excess.max(change.after.start.saturating_sub(theirs.end));
            let length = (change.before.start - at.0).saturating_sub(skipped + excess);
            if length > TOO_FEW {
                let (in_ours, in_theirs) = (at.0 + skipped, at.1 + skipped);
                shared.push((in_ours..in_ours + length, in_theirs..in_theirs + length));
            }
            at = (change.before.end, change.after.end);
            if at.0 >= ours.end {
                break;
            }
        }
        shared
    }
}

fn count_equal<'a>(pairs: impl Iterator<Item = (&'a &'a [u8], &'a &'a [u8])>) -> usize {
    pairs.take_while(|(one, other)| one == other).count()
}

#[cfg(test)]
mod tests {
    use super::{Changes, Piece, Texts, join};
    use crate::conflict_parts::changes::Change;

    /// Un repository preparato apposta può contenere migliaia di scontri.
    #[test]
    fn thousands_of_clashes_are_split_at_once() {
        const COUNT: usize = 50_000;
        let ours: Vec<&[u8]> = (0..COUNT * 2).map(|index| choose(index, b"ours")).collect();
        let theirs: Vec<&[u8]> = (0..COUNT * 2)
            .map(|index| choose(index, b"theirs"))
            .collect();
        let changes: Vec<_> = (0..COUNT)
            .map(|index| Change {
                before: index * 2..index * 2 + 1,
                after: index * 2..index * 2 + 1,
            })
            .collect();
        let texts = Texts {
            ours: &ours,
            theirs: &theirs,
            base: Some(COUNT * 2),
        };
        let changes = Changes {
            ours: changes.clone(),
            theirs: changes.clone(),
            between: changes,
        };
        let pieces = join(texts, &changes);
        let is_clash = |piece: &&Piece| matches!(piece, Piece::Clash { .. });
        assert_eq!(pieces.iter().filter(is_clash).count(), COUNT);
    }

    fn choose(index: usize, changed: &'static [u8]) -> &'static [u8] {
        if index.is_multiple_of(2) {
            changed
        } else {
            b"same"
        }
    }
}
