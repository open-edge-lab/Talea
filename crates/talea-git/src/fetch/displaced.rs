//! Branch di un remoto che qui non devono più vedersi, o non così.

use std::collections::BTreeMap;

use super::listed::Listed;
use super::rules::FetchRules;
use crate::object_id::ObjectId;
use crate::remote_names::Learned;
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
    /// Nulla: nel remoto non c'è, e l'utente non vuole più vederlo.
    Nothing,
    /// Il suo posto va a un altro: se era l'ultima traccia di qualche commit, un nome che la ricorda.
    Trace,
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

    /// Niente se può restare dov'è. `is_twice` vuol dire che git ne ricorda uno in un file e un altro, nello stesso
    /// posto, in un elenco.
    fn displaces(&self, name: &str, object: ObjectId, is_twice: bool) -> Option<Remains> {
        let Some(owner) = self.learned.owner_at(name) else {
            // Se lo contendono in tanti, o dove si trova deve stare un altro.
            return Some(Remains::Trace);
        };
        let Some(commit) = self.listed.commit_of(&owner.name) else {
            if self.learned.has_rivals(name) {
                return Some(Remains::Trace);
            }
            let is_unwanted = self.rules.prunes && self.rules.wants(&owner.name);
            // Dal terminale può averlo riscritto uno che qui non si può nemmeno indicare.
            let is_another = self.listed.is_unreadable_at(object.as_commit());
            return (is_unwanted || is_another).then_some(Remains::Nothing);
        };
        if !is_twice && object.as_commit() == commit {
            return None;
        }
        // Il nome che aveva nel remoto quello che si vede. Se non si sa, conta com'è scritto.
        let known = self.before.and_then(|before| before.sure_name_at(name));
        if known.unwrap_or(name) != owner.name {
            return Some(Remains::Trace);
        }
        // Scritto con altre lettere: si toglie e si riscrive, o git non troverebbe quello che è finito in un elenco.
        (is_twice || name != owner.name).then_some(Remains::History)
    }
}

#[cfg(test)]
mod tests {
    use super::super::listed::Listed;
    use super::super::rules::FetchRules;
    use super::Knowledge;
    use super::Remains::{self, History, Nothing, Trace};
    use crate::object_id::ObjectId;
    use crate::remote_names::{Evidence, Learned};
    use crate::work_file::IS_CASE_IGNORED;

    fn id(digit: char) -> ObjectId {
        ObjectId::parse(&digit.to_string().repeat(40)).unwrap()
    }

    fn sure_of(names: &[&str]) -> Learned {
        let mut learned = Learned::default();
        for name in names {
            learned.own(name);
        }
        learned
    }

    /// Chi se ne va, e che cosa ne resta.
    fn displaced(
        there: &[(&str, char)],
        here: &[(&'static str, char)],
        before: &Learned,
        rules: &FetchRules,
    ) -> Vec<(&'static str, Remains)> {
        let lines = there
            .iter()
            .map(|(name, digit)| format!("{}\trefs/heads/{name}\n", id(*digit)));
        let listed = Listed::parse(lines.collect::<String>().as_bytes());
        let evidence = Evidence {
            listed: listed.names().collect(),
            here: here.iter().map(|(name, _)| *name).collect(),
            before: Some(before),
            ..Evidence::default()
        };
        let learned = evidence.decide().learned;
        let knowledge = Knowledge {
            listed: &listed,
            learned: &learned,
            before: Some(before),
            rules,
        };
        let shown = here.iter().map(|(name, digit)| (*name, id(*digit)));
        let found = knowledge.find_displaced(shown);
        found.iter().map(|it| (it.name, it.remains)).collect()
    }

    #[test]
    fn whoever_is_in_the_way_leaves_a_trace() {
        let usual = FetchRules::usual("origin");
        let before = sure_of(&["topic", "gone", "main"]);
        let there = [("main", '1'), ("topic/part", '2')];
        let here = [("gone", '3'), ("main", '9'), ("topic", '4')];
        let found = displaced(&there, &here, &before, &usual);
        assert_eq!(found, [("topic", Trace)]);
        // Chi non vuole più vedere quelli che non ci sono non ne vuole nemmeno la traccia.
        let mut pruning = FetchRules::usual("origin");
        pruning.prunes = true;
        let found = displaced(&there, &here, &before, &pruning);
        assert_eq!(found, [("gone", Nothing), ("topic", Trace)]);
    }

    #[test]
    fn a_new_branch_is_not_the_old_one() {
        if !IS_CASE_IGNORED {
            return;
        }
        let usual = FetchRules::usual("origin");
        // `topic` non c'è più, ed è nato `Topic`: se si trova altrove, dove si trovava quello di prima va ricordato.
        let before = sure_of(&["topic"]);
        let found = |digit| displaced(&[("Topic", digit)], &[("topic", '1')], &before, &usual);
        assert_eq!(found('2'), [("topic", Trace)]);
        assert_eq!(found('1'), []);
        // Lo stesso branch, in una cartella scritta da altri: si riscrive, se si è mosso.
        let before = sure_of(&["release/1"]);
        let found = |digit| {
            let there = [("release/1", digit)];
            displaced(&there, &[("Release/1", '1')], &before, &usual)
        };
        assert_eq!(found('2'), [("Release/1", History)]);
        assert_eq!(found('1'), []);
        // Uno in un file e uno in un elenco.
        let here = [("Release/1", '3'), ("release/1", '1')];
        let found = displaced(&[("release/1", '1')], &here, &before, &usual);
        assert_eq!(found, [("Release/1", History), ("release/1", History)]);
    }
}
