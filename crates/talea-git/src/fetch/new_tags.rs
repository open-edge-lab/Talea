//! Portare qui i tag nuovi, dopo i branch: di solito solo quelli dei commit che ormai ci sono.
//!
//! Sapere che un commit manca costa: per ognuno git riguarda tutti i suoi file. Chiunque ne può creare migliaia su
//! commit che qui non arriveranno mai, e anche un progetto normale ne ha, dopo aver eliminato i branch delle versioni
//! vecchie. Perciò lo si guarda una volta sola, un po' per volta, e si ricorda la risposta.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use talea_core::WhyLeftOut;

use super::COMMAND;
use super::download::{Download, Look};
use super::rules::{FetchRules, WantedTags};
use super::tags::{ChosenTags, choose_tags};
use crate::error::GitError;
use crate::known_commits::{read_arrived, read_present};
use crate::known_references::{KnownReferences, TAGS};
use crate::network_failure::network_failure;
use crate::object_id::ObjectId;
use crate::reference_changes::{ReferenceChange, Unchanged};
use crate::remote_names::{Learned, Room};

/// Poi si lascia stare fino alla prossima volta.
const TIME_TO_LOOK: Duration = Duration::from_secs(5);

/// Ogni quanto ci si può fermare, più o meno.
const ONE_LOOK: Duration = Duration::from_millis(300);

impl Download<'_> {
    pub(super) async fn bring_tags(
        &self,
        rules: &FetchRules,
        look: &mut Look,
    ) -> Result<(), GitError> {
        // Mentre si scaricava l'utente può averne creati altri.
        let here = self.read_now().await?;
        let room = Room::for_tags(self.repository, rules.has_long_paths);
        let mut tags = choose_tags(&look.listed, here.tags().map(|(name, _)| name), room);
        if rules.tags == WantedTags::Usual {
            let present = self.find_present(&tags, &mut look.learned).await?;
            tags.new.retain(|_, tag| present.contains(&tag.target));
        }
        let objects = tags.new.values().map(|tag| tag.object).collect();
        if let Some(answer) = self.bring(&objects).await? {
            return Err(network_failure(answer, COMMAND));
        }
        let unwritten = self.write_tags(&tags, &here).await;
        if unwritten.all().next().is_some() {
            // Può averli scritti qualcun altro, proprio adesso.
            let here = self.read_now().await?;
            let missing = unwritten.all().filter(|it| here.get(it.name()).is_none());
            let names = missing.filter_map(|it| it.name().strip_prefix(TAGS));
            let names = names.map(|name| (name.to_owned(), WhyLeftOut::NotWritten));
            tags.left_out.extend(names);
        }
        look.learned.leave_out_tags(tags.left_out);
        self.remember(look);
        Ok(())
    }

    async fn write_tags(&self, tags: &ChosenTags, here: &KnownReferences) -> Unchanged {
        let changes = tags.new.iter().map(|(name, tag)| ReferenceChange::Create {
            name: format!("{TAGS}{name}"),
            to: tag.object,
        });
        let changes = changes.filter(|change| here.get(change.name()).is_none());
        self.change(changes.collect()).await
    }

    /// Fra i commit a cui portano i tag nuovi, quelli che ci sono già. Di quelli che mancano resta il ricordo.
    async fn find_present(
        &self,
        tags: &ChosenTags,
        learned: &mut Learned,
    ) -> Result<BTreeSet<ObjectId>, GitError> {
        let (git, repository) = (self.git.reader(), self.repository);
        let mut absent = learned.absent_tags().clone();
        // Un tag può essere stato eliminato, o spostato.
        absent.retain(|name, target| tags.new.get(name).is_some_and(|tag| tag.target == *target));
        let unknown = tags.new.iter();
        let unknown = unknown.filter(|(name, _)| !absent.contains_key(*name));
        let unknown: Vec<_> = unknown.collect();
        let waiting: BTreeSet<_> = unknown.iter().map(|(_, tag)| tag.target).collect();
        let mut waiting: Vec<_> = waiting.into_iter().collect();
        let (mut looked, mut present) = (BTreeSet::new(), BTreeSet::new());
        let start = Instant::now();
        let mut most = 64;
        while !waiting.is_empty() && start.elapsed() < TIME_TO_LOOK {
            self.network.stop_if_interrupted(COMMAND)?;
            let group = waiting.split_off(waiting.len().saturating_sub(most));
            let group: BTreeSet<_> = group.into_iter().collect();
            let began = Instant::now();
            present.extend(read_present(git, repository, &group).await?);
            looked.extend(group);
            most = if began.elapsed() < ONE_LOOK {
                most * 2
            } else {
                (most / 2).max(16)
            };
        }
        let missing = unknown
            .into_iter()
            .filter(|(_, tag)| looked.contains(&tag.target) && !present.contains(&tag.target));
        absent.extend(missing.map(|(name, tag)| (name.clone(), tag.target)));
        learned.remember_absent_tags(absent);
        Ok(present)
    }

    /// Sono arrivati dei commit, e fra loro possono esserci quelli di tag che finora mancavano: la prossima volta si
    /// guarda di nuovo.
    pub(super) async fn look_again_for_tags(
        &self,
        learned: &mut Learned,
        new: &BTreeSet<ObjectId>,
    ) -> Result<(), GitError> {
        if new.is_empty() || learned.absent_tags().is_empty() {
            return Ok(());
        }
        let known = self.network.known().branches_of(self.remote);
        let known = known.map(|(_, object)| object);
        let arrived = read_arrived(self.git.reader(), self.repository, new, known).await?;
        let mut absent = learned.absent_tags().clone();
        absent.retain(|_, target| !arrived.contains(target));
        learned.remember_absent_tags(absent);
        Ok(())
    }
}
