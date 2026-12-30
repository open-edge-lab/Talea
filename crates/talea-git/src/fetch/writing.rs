//! Scrivere i nomi dei branch appena scaricati.

use std::collections::{BTreeMap, BTreeSet};

use super::displaced::{Knowledge, Remains};
use super::download::{Download, Look};
use super::removing::{Leaving, Overwritten};
use super::rules::FetchRules;
use crate::error::GitError;
use crate::known_commits::{is_contained, read_present};
use crate::known_references::{KnownReferences, REMOTES, TAGS};
use crate::object_id::ObjectId;
use crate::reference_changes::{ReferenceChange, Unchanged, change_references};
use crate::remote_names::Room;
use crate::work_file::{IS_CASE_IGNORED, folded};

impl Download<'_> {
    /// Prima se ne va chi non deve più vedersi, poi arrivano gli altri: per il disco possono essere lo stesso file.
    pub(super) async fn write_branches(
        &self,
        rules: &FetchRules,
        look: &mut Look,
    ) -> Result<(), GitError> {
        let at_first = self.read_now().await?;
        let start = self.start_of_names();
        let leaving = self.find_leaving(rules, look, &at_first);
        self.note_places(look, &leaving, &at_first);
        let mut rewriting = BTreeSet::new();
        let mut later = None;
        if !leaving.is_empty() {
            rewriting = self.remove(&leaving, look).await?;
            later = Some(self.read_now().await?);
        }
        let here = later.as_ref().unwrap_or(&at_first);
        let returning = self.find_returning(rules, look, &leaving, here).await?;
        let freed = self.free_places(look, &leaving, here, &returning);
        // Prima di scriverli: se ci si ferma a metà si sa già come si chiamano.
        self.remember(look);
        let mut unwritten = Unchanged::default();
        let plan = self.plan(rules, look, here, &freed);
        for changes in plan.into_iter().chain([returning]) {
            unwritten.join(self.change(changes).await);
        }
        if unwritten.all().next().is_some() {
            let here = self.tell_unwritten(rules, look, &unwritten).await?;
            let names = unwritten
                .all()
                .filter_map(|it| it.name().strip_prefix(&start));
            // Può averne appena scritto uno un altro programma.
            let is_gone = |name: &&str| !here.contains_key(&folded(name));
            self.forget_logs(names.filter(|name| rewriting.contains(*name) && is_gone(name)));
        }
        Ok(())
    }

    fn find_leaving<'h>(
        &self,
        rules: &FetchRules,
        look: &Look,
        here: &'h KnownReferences,
    ) -> Leaving<'h> {
        let knowledge = Knowledge {
            listed: &look.listed,
            learned: &look.learned,
            before: look.before.as_ref(),
            rules,
            room: Room::for_branches(self.repository, self.remote, rules.has_long_paths),
            was_here: &|name, object| self.was_here(name, object),
        };
        let shown = || here.branches_of(self.remote);
        let displaced = knowledge.find_displaced(shown());
        let overwritten = knowledge.find_overwritten(shown(), &displaced);
        let overwritten = overwritten.into_iter();
        let overwritten = overwritten.map(|(name, seen)| self.read_overwritten(name, seen));
        Leaving {
            overwritten: overwritten.collect(),
            displaced,
        }
    }

    /// Vero se era già lì quando ci si è collegati.
    fn was_here(&self, name: &str, object: ObjectId) -> bool {
        let known = self.network.known();
        known.get(&format!("{}{name}", self.start_of_names())) == Some(object)
    }

    /// Di chi resta anche se il remoto non lo elenca si ricorda dove si trova.
    fn note_places(&self, look: &mut Look, leaving: &Leaving<'_>, here: &KnownReferences) {
        let displaced = leaving.displaced.iter();
        let displaced: BTreeSet<_> = displaced.map(|branch| branch.name).collect();
        for (name, object) in here.branches_of(self.remote) {
            let owner = look.learned.owner_at(name);
            let is_gone = owner.is_some_and(|owner| look.is_gone(&owner.name));
            if is_gone && !displaced.contains(name) && self.was_here(name, object) {
                look.learned.found_at(name, object.as_commit());
            }
        }
    }

    /// Branch che nel remoto non ci sono più, e che un altro programma aveva coperto: tornano dov'erano, come se non
    /// fosse successo nulla.
    async fn find_returning(
        &self,
        rules: &FetchRules,
        look: &Look,
        leaving: &Leaving<'_>,
        here: &KnownReferences,
    ) -> Result<Vec<ReferenceChange>, GitError> {
        let (start, shown) = (self.start_of_names(), here.places_of(self.remote));
        let is_his = |branch: &&Overwritten| {
            let owner = look.learned.owner_at(&branch.name);
            let is_his = owner.is_some_and(|owner| owner.name == branch.name);
            !rules.prunes && is_his && look.is_gone(&branch.name)
        };
        let returning = leaving.overwritten.iter().filter(is_his);
        let changes = returning.filter_map(|branch| {
            let (name, to) = (format!("{start}{}", branch.name), branch.last);
            // Tolto il file dell'altro può ricomparire il suo, com'era l'ultima volta che git lo ha messo in un elenco.
            match here.get(&name) {
                Some(from) => (from != to).then_some(ReferenceChange::Move { name, from, to }),
                None if shown.contains_key(&folded(&branch.name)) => None,
                None => Some(ReferenceChange::Create { name, to }),
            }
        });
        let changes: Vec<_> = changes.collect();
        if changes.is_empty() {
            return Ok(changes);
        }
        let commits = changes.iter().filter_map(ReferenceChange::to).collect();
        let present = read_present(self.git.reader(), self.repository, &commits).await?;
        let is_present =
            |change: &ReferenceChange| change.to().is_some_and(|to| present.contains(&to));
        Ok(changes.into_iter().filter(is_present).collect())
    }

    /// Restituisce i posti rimasti liberi. Dove invece c'è ancora chi doveva andarsene, chi arriva aspetta: con il suo
    /// nome si vedrebbe l'altro.
    fn free_places(
        &self,
        look: &mut Look,
        leaving: &Leaving<'_>,
        here: &KnownReferences,
        returning: &[ReferenceChange],
    ) -> BTreeSet<String> {
        let start = self.start_of_names();
        let shown = here.places_of(self.remote);
        let returning = returning
            .iter()
            .filter_map(|it| it.name().strip_prefix(&start));
        let returning: BTreeSet<_> = returning.map(folded).collect();
        let mut freed = BTreeSet::new();
        for branch in &leaving.displaced {
            let place = folded(branch.name);
            let is_still_there =
                here.get(&format!("{start}{}", branch.name)) == Some(branch.object);
            if is_still_there && branch.remains != Remains::History {
                let known = look.known_at(branch.name, branch.object);
                look.learned.leave_place(branch.name, known);
            } else if !shown.contains_key(&place) {
                if !returning.contains(&place) {
                    look.learned.forget_seen(branch.name);
                }
                freed.insert(place);
            }
        }
        freed
    }

    /// Che cosa scrivere, per primo ciò che conta di più: se non si riuscisse a scrivere troppi nomi, gli altri
    /// dovrebbero aspettare. `freed` sono i posti che Talea ha appena liberato.
    fn plan(
        &self,
        rules: &FetchRules,
        look: &Look,
        here: &KnownReferences,
        freed: &BTreeSet<String>,
    ) -> [Vec<ReferenceChange>; 3] {
        let start = self.start_of_names();
        let before = self.network.known().places_of(self.remote);
        let shown = here.places_of(self.remote);
        let mut plan = <[Vec<_>; 3]>::default();
        for (name, commit) in look.targets() {
            let place = folded(name);
            let from = shown.get(&place).copied();
            // Intanto lo ha scritto qualcun altro, che ne sa di più: per esempio chi ha appena inviato dal terminale.
            let is_newer = !freed.contains(&place)
                && from != before.get(&place).copied()
                && !from.is_some_and(|object| look.is_of_a_rival(name, object));
            let (full, to) = (format!("{start}{name}"), ObjectId::of_commit(commit));
            let change = match from {
                _ if is_newer => continue,
                Some(from) if from == to => continue,
                Some(from) => ReferenceChange::Move {
                    name: full,
                    from,
                    to,
                },
                None => ReferenceChange::Create { name: full, to },
            };
            plan[look.turn_of(name, rules)].push(change);
        }
        plan
    }

    /// Dei nomi che non si sono potuti scrivere l'utente deve sapere, e al loro posto non deve vedere altro.
    /// Restituisce ciò che c'è adesso.
    async fn tell_unwritten(
        &self,
        rules: &FetchRules,
        look: &mut Look,
        unwritten: &Unchanged,
    ) -> Result<BTreeMap<String, ObjectId>, GitError> {
        // Può averli scritti qualcun altro, proprio adesso.
        let here = self.read_now().await?;
        let shown = here.places_of(self.remote);
        let start = self.start_of_names();
        for change in unwritten.all() {
            let Some(name) = change.name().strip_prefix(&start) else {
                continue;
            };
            let found = shown.get(&folded(name)).copied();
            let is_just_written = found.is_some_and(|object| {
                let is_right = look.listed.commit_of(name) == Some(object.as_commit());
                // Lo ha appena scritto un altro programma, che ne sa di più.
                is_right || found != change.from() && !look.is_of_a_rival(name, object)
            });
            if is_just_written {
                continue;
            }
            let before = look.before.as_ref().and_then(|it| it.owner_at(name));
            let seen = before.and_then(|owner| owner.commit);
            let is_known = found.is_none_or(|object| seen == Some(object.as_commit()));
            let is_behind = is_known || {
                // Un commit che porta a quello del remoto è suo, chiunque ce lo abbia messo.
                let there = look.listed.commit_of(name).map(ObjectId::of_commit);
                let ends = found.zip(there).filter(|_| look.is_important(name, rules));
                match ends {
                    Some((here, there)) => {
                        is_contained(self.git.reader(), self.repository, here, there).await?
                    }
                    None => false,
                }
            };
            if is_behind {
                look.learned.stay_behind(name, seen);
            } else {
                // Può avercelo messo un altro programma, e non essere lui.
                look.learned.leave_place(name, None);
            }
        }
        let name_of = |it: &ReferenceChange| Some(it.name().strip_prefix(&start)?.to_owned());
        // Di quelli a cui non si è arrivati vale ciò che si sapeva.
        let before = look.before.as_ref();
        let had_failed = |name: &String| before.is_some_and(|before| before.has_failed(name));
        let untried = unwritten.untried.iter().filter_map(name_of);
        let failed = unwritten.failed.iter().filter_map(name_of);
        let failed: Vec<_> = failed.chain(untried.filter(had_failed)).collect();
        for name in failed {
            look.learned.fail(&name);
        }
        self.remember(look);
        Ok(shown)
    }

    /// Resta su disco: con che nome si vede ogni branch, e chi non si è potuto scaricare.
    pub(super) fn remember(&self, look: &Look) {
        let names = self.network.names();
        names.change(self.repository, self.remote, |known| {
            known.clone_from(&look.learned);
            if !IS_CASE_IGNORED {
                // Qui ogni branch si vede già con il suo.
                known.disown_all();
            }
        });
    }

    /// Restituisce ciò che non si è potuto cambiare.
    pub(super) async fn change(&self, changes: Vec<ReferenceChange>) -> Unchanged {
        let why = format!("fetch {}", self.remote);
        change_references(self.git, self.repository, &why, changes).await
    }

    pub(super) async fn read_now(&self) -> Result<KnownReferences, GitError> {
        let own = format!("{REMOTES}{}", self.remote);
        KnownReferences::read(self.git.reader(), self.repository, &[&own, TAGS]).await
    }
}
