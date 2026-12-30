//! Quali branch di un remoto scaricare, quando il disco non li distingue tutti.
//!
//! Che un branch ci fosse già, o che sia scritto in minuscolo, non dice nulla: lo decide chi lo crea. Contano solo due
//! cose: qual è il branch principale, e quale ne segue uno locale. Ma il nome che si segue può venire da come il disco
//! scrive una cartella: allora conta solo se Talea lo aveva già visto nel remoto.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::WhyLeftOut;

use super::learned::{Learned, Owner};
use super::writable::Room;
use crate::work_file::folded;

/// Ciò che si sa prima di scegliere.
#[derive(Debug, Default)]
pub(crate) struct Evidence<'a> {
    /// I branch che ci sono nel remoto, come li elenca lui.
    pub listed: BTreeSet<&'a str>,
    /// Quelli che qui non si possono nemmeno indicare.
    pub unreadable: BTreeSet<&'a str>,
    /// Quello principale, se si sa.
    pub main: Option<&'a str>,
    /// Vero se lo ha appena detto il remoto. Quello che si ricorda qui può essere di prima.
    pub is_main_told: bool,
    /// Quelli che ne segue uno locale.
    pub followed: BTreeSet<&'a str>,
    /// Quelli che si vedono qui.
    pub here: BTreeSet<&'a str>,
    /// Ciò che si era imparato la volta prima.
    pub before: Option<&'a Learned>,
    pub room: Room,
}

/// La scelta, e se qualcuno è rimasto fuori senza una ragione vera.
#[derive(Debug, Default)]
pub(crate) struct Decision {
    pub learned: Learned,
    pub has_doubts: bool,
}

impl Evidence<'_> {
    pub fn decide(&self) -> Decision {
        let mut decided = Learned::default();
        let mut has_doubts = false;
        let mut places: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for name in &self.unreadable {
            decided.leave_out(name, WhyLeftOut::NotAllowed);
        }
        for name in &self.listed {
            match self.room.refuses(name) {
                Some(why) => decided.leave_out(name, why),
                None => places.entry(folded(name)).or_default().push(name),
            }
        }
        let gone = self.followed.iter().copied();
        let gone = gone.filter(|name| self.is_sure_of(name) && !self.listed.contains(name));
        let gone: BTreeMap<_, _> = gone.map(|name| (folded(name), name)).collect();
        for (place, group) in &places {
            let known = [self.main].into_iter().flatten();
            let known = known.chain(group.iter().copied().filter(|name| self.is_followed(name)));
            let proven = known.into_iter().find(|name| group.contains(name));
            // Un branch che si seguiva non c'è più, e al suo posto ne è nato un altro: non deve sembrare lo stesso.
            let gone = gone.get(place).filter(|_| proven.is_none());
            let owner = proven.or(gone.copied()).or(match group[..] {
                [only] => Some(only),
                _ => None,
            });
            let is_by_memory = group.len() > 1 && proven == self.main && !self.is_main_told;
            has_doubts |= owner.is_none() || (is_by_memory && proven.is_some());
            for name in group.iter().filter(|name| Some(**name) != owner) {
                let other = owner.or(group.iter().copied().find(|other| other != name));
                let other = other.unwrap_or_default().to_owned();
                let why = if gone.is_some() {
                    WhyLeftOut::InPlaceOf { followed: other }
                } else {
                    WhyLeftOut::SameFile { other }
                };
                decided.leave_out(name, why);
            }
            if let Some(owner) = owner {
                decided.own(owner, None);
            }
        }
        has_doubts |= self.leave_out_nested(&mut decided);
        self.remember_others(&mut decided, gone.values().copied());
        Decision {
            learned: decided,
            has_doubts,
        }
    }

    /// Un branch locale lo segue, e il suo nome non viene da come lo scrive il disco. Di un file conta l'ultimo che lo
    /// ha scritto, e quindi il commit è suo; di una cartella il primo.
    fn is_followed(&self, name: &str) -> bool {
        self.followed.contains(name) && (!name.contains('/') || self.is_sure_of(name))
    }

    /// Vero se Talea aveva letto proprio questo nome in un elenco del remoto. Vale anche se poi non era riuscita a
    /// scriverlo.
    fn is_sure_of(&self, name: &str) -> bool {
        self.before.is_some_and(|before| {
            let why = before.left_out().get(name);
            before.is_sure_of(name) || why == Some(&WhyLeftOut::NotWritten)
        })
    }

    /// Dove c'è un file non può esserci una cartella: `Main/x` non può stare accanto a `main`. Cede chi non si segue, e
    /// fra due qualunque quello che da solo ne nasconderebbe tanti: vero se è successo.
    fn leave_out_nested(&self, decided: &mut Learned) -> bool {
        let rank = |name: &str| {
            if self.main == Some(name) {
                2
            } else {
                u8::from(self.is_followed(name))
            }
        };
        let names: Vec<_> = decided
            .owners
            .values()
            .map(|owner| owner.name.clone())
            .collect();
        let mut pairs = Vec::new();
        for below in &names {
            let place = folded(below);
            let folders = place.match_indices('/').map(|(end, _)| &place[..end]);
            let above = folders.filter_map(|folder| decided.owners.get(folder));
            pairs.extend(above.map(|above| (above.name.clone(), below.clone())));
        }
        let gives_way = |(above, below): &&(String, String)| {
            let (above, below) = (rank(above), rank(below));
            above == 0 || above < below
        };
        let has_doubts = pairs.iter().any(|(above, below)| {
            let (above, below) = (rank(above), rank(below));
            above + below == 0 || (above.max(below) == 2 && !self.is_main_told)
        });
        let (weak, strong): (Vec<_>, Vec<_>) = pairs.iter().partition(gives_way);
        let weak: BTreeMap<_, _> = weak
            .into_iter()
            .map(|(above, below)| (above, below))
            .collect();
        let strong = strong
            .into_iter()
            .filter(|(above, _)| !weak.contains_key(above));
        let leaving = strong
            .map(|(above, below)| (below, above))
            .chain(weak.clone());
        for (name, other) in leaving {
            decided.owners.remove(&folded(name));
            let other = other.clone();
            let why = WhyLeftOut::SameFile { other };
            decided.leave_out(name, why);
        }
        has_doubts
    }

    /// Quelli che nel remoto non ci sono più, dove nessun altro ne ha preso il posto. Tengono il nome che avevano: se
    /// poi ne nasce uno nello stesso posto lo si nota.
    fn remember_others<'n>(&'n self, decided: &mut Learned, gone: impl Iterator<Item = &'n str>) {
        for name in gone.chain(self.here.iter().copied()) {
            let is_taken = decided.owner_at(name).is_some()
                || decided.is_contested(name)
                || decided.is_in_the_way(name);
            // Di quello che non si era potuto togliere non si sa il nome.
            let is_unknown = self.before.is_some_and(|before| before.is_contested(name));
            if is_taken || is_unknown || self.room.is_forbidden(name) {
                continue;
            }
            let known = self.before.and_then(|before| before.owner_at(name));
            let owner = known.cloned();
            let owner = owner.unwrap_or_else(|| Owner::seen(name, None));
            decided.owners.insert(folded(&owner.name), owner);
        }
    }
}

#[cfg(test)]
mod tests;
