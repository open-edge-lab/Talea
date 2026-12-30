//! Branch di un remoto che qui non devono più vedersi, o non così.

use std::collections::{BTreeMap, BTreeSet};

use super::listed::Listed;
use super::rules::FetchRules;
use crate::object_id::ObjectId;
use crate::remote_names::{Learned, Owner, Room};
use crate::work_file::folded;

/// Un branch da togliere, con il nome che si vede qui.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Displaced<'a> {
    pub name: &'a str,
    pub object: ObjectId,
    pub remains: Remains,
}

/// Che cosa ne resta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Remains {
    /// Nulla: nel remoto non c'è e l'utente non vuole più vederlo, o qui non è mai stato di nessuno.
    Nothing,
    /// I suoi commit, in un posto di Talea: il suo va ad altri, o non si sa di chi sia.
    Commits,
    /// Tutta la sua storia: nel remoto c'è ancora, e si riscrive subito.
    History,
}

/// Ciò che si sa quando si decide.
pub(super) struct Knowledge<'a> {
    pub listed: &'a Listed,
    /// Di chi è ogni posto, adesso e la volta prima.
    pub learned: &'a Learned,
    pub before: Option<&'a Learned>,
    pub rules: &'a FetchRules,
    pub room: Room,
    /// Vero se era già lì prima di chiedere l'elenco al remoto. Di chi è arrivato dopo, l'elenco non può dire nulla.
    pub was_here: &'a dyn Fn(&str, ObjectId) -> bool,
}

impl Knowledge<'_> {
    /// `shown` sono i branch di un remoto come li mostra il disco. Uno che nel remoto non c'è più resta dov'era, se
    /// nessun altro ne vuole il posto.
    pub fn find_displaced<'s>(
        &self,
        shown: impl Iterator<Item = (&'s str, ObjectId)>,
    ) -> Vec<Displaced<'s>> {
        let mut places: BTreeMap<String, Vec<(&str, ObjectId)>> = BTreeMap::new();
        for (name, object) in shown.filter(|(name, _)| !self.rules.is_from_elsewhere(name)) {
            places.entry(folded(name)).or_default().push((name, object));
        }
        let groups = places.values();
        let found = groups.flat_map(|group| {
            let is_twice = group.len() > 1;
            group.iter().filter_map(move |(name, object)| {
                let remains = self.displaces(name, *object, is_twice)?;
                Some(Displaced {
                    name,
                    object: *object,
                    remains,
                })
            })
        });
        found.collect()
    }

    /// I branch al cui posto un altro programma ha scritto altro, e dove li aveva visti Talea: a quei commit può non
    /// portare più nessuno.
    pub fn find_overwritten<'s>(
        &self,
        shown: impl Iterator<Item = (&'s str, ObjectId)>,
        displaced: &[Displaced<'_>],
    ) -> Vec<(&str, ObjectId)> {
        // Chi si toglie perché l'utente non vuole più vederlo non deve tornare.
        let leaving = displaced.iter().filter(|it| it.remains == Remains::Commits);
        let leaving: BTreeSet<_> = leaving.map(|branch| branch.name).collect();
        let found = shown.filter_map(|(name, object)| {
            let known = self.before?.owner_at(name)?;
            let seen = ObjectId::of_commit(known.commit?);
            let now = self.learned.owner_at(&known.name);
            let is_his =
                now.is_some_and(|now| (&now.name, now.is_sure) == (&known.name, known.is_sure));
            let has_lost_it = !is_his || (leaving.contains(name) && self.is_gone(&known.name));
            (seen != object && has_lost_it).then_some((known.name.as_str(), seen))
        });
        found.collect()
    }

    /// Vero se il remoto non lo elenca.
    fn is_gone(&self, name: &str) -> bool {
        self.listed.commit_of(name).is_none()
    }

    /// Niente se può restare dov'è. `is_twice` vuol dire che git ne ricorda uno in un file e un altro, nello stesso
    /// posto, in un elenco.
    fn displaces(&self, name: &str, object: ObjectId, is_twice: bool) -> Option<Remains> {
        if self.room.is_forbidden(name) {
            // Per esempio `main.LOCK`: finché c'è, git crede che qualcuno stia cambiando `main`.
            return Some(self.what_remains_of(name));
        }
        // L'altra volta non lo si era potuto togliere, e non si sa che cosa sia.
        let is_unknown = self.before.is_some_and(|before| before.is_contested(name));
        let Some(owner) = self.learned.owner_at(name) else {
            let is_unwanted = self.learned.has_rivals(name) || self.learned.is_in_the_way(name);
            // Se nessuno ne vuole il posto è appena arrivato: per esempio lo ha appena inviato l'utente.
            return (is_unknown || is_unwanted).then(|| self.what_remains_of(name));
        };
        let Some(commit) = self.listed.commit_of(&owner.name) else {
            return self.displaces_gone(name, object, owner);
        };
        if !is_twice && object.as_commit() == commit {
            return None;
        }
        let is_same = match self.before.and_then(|before| before.owner_at(name)) {
            Some(known) => known.is_sure && known.name == owner.name,
            // Talea qui non lo aveva mai visto: conta com'è scritto.
            None => !is_unknown && name == owner.name,
        };
        if !is_same {
            return Some(Remains::Commits);
        }
        // Scritto con altre lettere: si toglie e si riscrive, o git non troverebbe quello che è finito in un elenco.
        (is_twice || name != owner.name).then_some(Remains::History)
    }

    /// Di ciò che qui non è mai stato di nessuno non si tiene nulla: chiunque ne può creare a migliaia, e per due
    /// branch che si confondono un editor ce ne riporta uno ogni volta. Non vale quando Talea non ha ancora visto
    /// nessuno.
    fn what_remains_of(&self, name: &str) -> Remains {
        let is_nobodys = self.before.is_some_and(|before| {
            let is_new = before.owner_at(name).is_none() && !before.is_unknown(name);
            before.is_listed() && is_new
        });
        let was_contested = self.before.is_some_and(|before| before.has_rivals(name));
        if is_nobodys && (self.room.is_forbidden(name) || was_contested) {
            Remains::Nothing
        } else {
            Remains::Commits
        }
    }

    /// Come [`Self::displaces`], per uno che nel remoto non c'è più.
    fn displaces_gone(&self, name: &str, object: ObjectId, owner: &Owner) -> Option<Remains> {
        let has_moved = owner.commit.map(ObjectId::of_commit) != Some(object);
        if has_moved && self.is_a_twin(name, object, owner) {
            return Some(Remains::Commits);
        }
        // Che manchi nell'elenco non dice sempre qualcosa: l'utente può non riceverlo, e averlo aggiornato a mano, o è
        // arrivato dopo che lo si era letto.
        let is_gone = self.rules.wants(&owner.name) && (self.was_here)(name, object);
        (self.rules.prunes && is_gone).then_some(Remains::Nothing)
    }

    /// Vero se un altro programma ci ha scritto di certo un altro branch, che per il disco è lo stesso: nel remoto ce
    /// n'è uno proprio lì, il file porta il suo nome, o ha un nome che non è testo e git ne ha inventato uno.
    ///
    /// Una cartella resta scritta come la prima volta: se cambia solo quella non lo si può sapere. Allora resta ciò che
    /// c'è, come per git: di solito è lo stesso branch, andato avanti prima di essere eliminato.
    fn is_a_twin(&self, name: &str, object: ObjectId, owner: &Owner) -> bool {
        let file = |name: &str| name.rsplit('/').next().map(str::to_owned);
        let mut rivals = self.learned.rivals_of(name);
        rivals.any(|rival| self.listed.commit_of(rival) == Some(object.as_commit()))
            || file(name) != file(&owner.name)
            || self.listed.is_invented(name)
    }
}

#[cfg(test)]
mod tests;
