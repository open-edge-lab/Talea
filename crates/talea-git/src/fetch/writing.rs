//! Scrivere i nomi dei branch e dei tag appena scaricati.

use std::collections::BTreeSet;

use talea_core::WhyLeftOut;

use super::displaced::Knowledge;
use super::download::{Download, Look};
use super::rules::FetchRules;
use super::tags::ChosenTags;
use crate::error::GitError;
use crate::known_references::{KnownReferences, REMOTES, TAGS};
use crate::object_id::ObjectId;
use crate::reference_changes::{ReferenceChange, change_references};
use crate::work_file::{IS_CASE_IGNORED, folded};

/// Nomi che non si sono potuti scrivere, e perché.
pub(super) struct Unwritten {
    pub names: Vec<String>,
    reason: Option<GitError>,
}

impl Download<'_> {
    /// Prima se ne va chi non deve più vedersi, poi arrivano gli altri: per il disco possono essere lo stesso file.
    pub(super) async fn write_names(
        &self,
        rules: &FetchRules,
        look: Look,
        tags: ChosenTags,
    ) -> Result<(), GitError> {
        let mut here = self.read_now().await?;
        let knowledge = Knowledge {
            listed: &look.listed,
            learned: &look.learned,
            before: look.before.as_ref(),
            rules,
        };
        let displaced = knowledge.find_displaced(here.branches_of(self.remote));
        let freed: BTreeSet<_> = displaced.iter().map(|branch| folded(branch.name)).collect();
        let mut rewriting = BTreeSet::new();
        if !displaced.is_empty() {
            rewriting = self.remove(&displaced, &here, &look).await?;
            here = self.read_now().await?;
        }
        // Prima di scriverli: se ci si ferma a metà si sa già come si chiamano.
        let mut learned = look.learned.clone();
        learned.leave_out_tags(tags.left_out.clone());
        let names = self.network.names();
        names.change(self.repository, self.remote, |known| {
            known.clone_from(&learned);
        });
        let branches = self.write_branches(&look, &here, &freed).await;
        self.forget_logs(
            branches
                .names
                .iter()
                .filter(|name| rewriting.contains(*name)),
        );
        let new_tags = self.write_tags(&tags, &here).await;
        let Some(reason) = branches.reason.or(new_tags.reason) else {
            return Ok(());
        };
        if !IS_CASE_IGNORED {
            // Qui non si ricorda chi resta fuori: l'utente lo deve sapere adesso.
            return Err(reason);
        }
        // Può averli scritti qualcun altro, proprio adesso.
        let here = self.read_now().await?;
        let shown = here.places_of(self.remote);
        for name in branches.names {
            let target = look.listed.commit_of(&name).map(ObjectId::of_commit);
            if shown.get(&folded(&name)).copied() != target {
                learned.leave_out(&name, WhyLeftOut::NotWritten);
            }
        }
        let mut left_out = tags.left_out;
        for name in new_tags.names {
            if here.get(&format!("{TAGS}{name}")).is_none() {
                left_out.insert(name, WhyLeftOut::NotWritten);
            }
        }
        learned.leave_out_tags(left_out);
        names.change(self.repository, self.remote, |known| *known = learned);
        Ok(())
    }

    /// `freed` sono i posti che Talea ha appena liberato.
    async fn write_branches(
        &self,
        look: &Look,
        here: &KnownReferences,
        freed: &BTreeSet<String>,
    ) -> Unwritten {
        let start = self.start_of_names();
        let at_first = self.network.known().places_of(self.remote);
        let shown = here.places_of(self.remote);
        let changes = look.targets().filter_map(|(name, commit)| {
            let place = folded(name);
            let from = shown.get(&place).copied();
            // Intanto lo ha scritto qualcun altro, che ne sa di più: per esempio chi ha appena inviato dal terminale.
            let is_newer = !freed.contains(&place)
                && from != at_first.get(&place).copied()
                && !from.is_some_and(|object| look.is_of_a_rival(name, object));
            let (name, to) = (format!("{start}{name}"), ObjectId::of_commit(commit));
            match from {
                _ if is_newer => None,
                Some(from) if from == to => None,
                Some(from) => Some(ReferenceChange::Move { name, from, to }),
                None => Some(ReferenceChange::Create { name, to }),
            }
        });
        self.change(changes.collect(), &start).await
    }

    async fn write_tags(&self, tags: &ChosenTags, here: &KnownReferences) -> Unwritten {
        let changes = tags.new.iter().map(|(name, tag)| ReferenceChange::Create {
            name: format!("{TAGS}{name}"),
            to: tag.object,
        });
        let changes = changes.filter(|change| here.get(change.name()).is_none());
        self.change(changes.collect(), TAGS).await
    }

    /// `start` è l'inizio dei nomi, che nella risposta non c'è.
    pub(super) async fn change(&self, changes: Vec<ReferenceChange>, start: &str) -> Unwritten {
        let why = format!("fetch {}", self.remote);
        let unchanged = change_references(self.git, self.repository, &why, changes).await;
        let names = unchanged.changes.iter().map(ReferenceChange::name);
        let names = names.filter_map(|name| name.strip_prefix(start));
        Unwritten {
            names: names.map(str::to_owned).collect(),
            reason: unchanged.reason,
        }
    }

    async fn read_now(&self) -> Result<KnownReferences, GitError> {
        let own = format!("{REMOTES}{}", self.remote);
        KnownReferences::read(self.git.reader(), self.repository, &[&own, TAGS]).await
    }
}
