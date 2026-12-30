//! Scrivere i nomi dei branch appena scaricati.

use std::collections::{BTreeMap, BTreeSet};

use super::displaced::{Knowledge, Remains};
use super::download::{Download, Look};
use super::removing::{Leaving, Removal};
use super::rules::FetchRules;
use crate::error::GitError;
use crate::known_references::{KnownReferences, REMOTES, TAGS};
use crate::object_id::ObjectId;
use crate::reference_changes::{ReferenceChange, Unchanged, change_references};
use crate::reference_logs::is_from_the_user;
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
        let mut removal = Removal::default();
        let mut later = None;
        if !leaving.displaced.is_empty() || !leaving.overwritten.is_empty() {
            removal = self.remove(&leaving, &at_first, look, rules).await?;
            later = Some(self.read_now().await?);
        }
        let here = later.as_ref().unwrap_or(&at_first);
        let shown = here.places_of(self.remote);
        let mut freed = BTreeSet::new();
        for branch in &leaving.displaced {
            let place = folded(branch.name);
            if !shown.contains_key(&place) {
                look.learned.forget_seen(branch.name);
                freed.insert(place);
            } else if branch.remains != Remains::History {
                // Non lo si è potuto togliere: con il nome di chi doveva prenderne il posto, sembrerebbe lui.
                let known = look.known_at(branch.name, branch.object);
                look.learned.leave_place(branch.name, known);
                // Finché resta lì, a quei commit porta lui.
                removal.moving.remove(&place);
            }
        }
        for trace in removal.traces.keys() {
            look.learned.saw(trace);
        }
        // Prima di scriverli: se ci si ferma a metà si sa già come si chiamano.
        self.remember(look);
        let mut unwritten = Unchanged::default();
        for changes in self.plan(rules, look, here, &freed) {
            unwritten.join(self.change(changes).await);
        }
        if unwritten.all().next().is_some() {
            let here = self.tell_unwritten(look, &unwritten).await?;
            let names = unwritten
                .all()
                .filter_map(|it| it.name().strip_prefix(&start));
            // Può averne appena scritto uno un altro programma.
            let is_gone = |name: &&str| !here.contains_key(&folded(name));
            self.forget_logs(
                names.filter(|name| removal.rewriting.contains(*name) && is_gone(name)),
            );
        }
        if !removal.traces.is_empty() {
            self.drop_useless(&removal).await?;
        }
        Ok(())
    }

    fn find_leaving<'h>(
        &self,
        rules: &FetchRules,
        look: &Look,
        here: &'h KnownReferences,
    ) -> Leaving<'h> {
        let at_first = self.network.known().places_of(self.remote);
        let knowledge = Knowledge {
            listed: &look.listed,
            learned: &look.learned,
            before: look.before.as_ref(),
            rules,
            room: Room::for_branches(self.repository, self.remote, rules.has_long_paths),
            is_own: &|name| is_from_the_user(self.repository, self.remote, name),
            was_here: &|name, object| at_first.get(&folded(name)) == Some(&object),
        };
        let displaced = knowledge.find_displaced(here.branches_of(self.remote));
        let overwritten = knowledge.find_overwritten(here.branches_of(self.remote), &displaced);
        let overwritten = overwritten.into_iter();
        let overwritten = overwritten.map(|(name, object)| (name.to_owned(), object));
        Leaving {
            overwritten: overwritten.collect(),
            displaced,
        }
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
            if is_known || is_from_the_user(self.repository, self.remote, name) {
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
