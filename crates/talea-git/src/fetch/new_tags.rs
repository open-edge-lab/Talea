//! Portare qui i tag nuovi, dopo i branch: di solito solo quelli dei commit che ormai ci sono.
//!
//! Sapere che un commit manca costa: per ognuno git riguarda tutti i suoi file. Chiunque ne può creare migliaia su
//! commit che qui non arriveranno mai, e anche un progetto normale ne ha, dopo aver eliminato i branch delle versioni
//! vecchie. Perciò lo si guarda una volta sola, un po' per volta, e si ricorda la risposta.

use std::collections::BTreeSet;
use std::hash::{BuildHasher, RandomState};
use std::time::{Duration, Instant};

use talea_core::{RepositoryLayout, WhyLeftOut};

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
use crate::remote_names::Room;
use crate::runner::{ChangingGit, Network};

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
            let present = self.find_present(&tags, look).await?;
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
        look: &mut Look,
    ) -> Result<BTreeSet<ObjectId>, GitError> {
        let (git, repository) = (self.git.reader(), self.repository);
        let mut absent = look.learned.absent_tags().clone();
        // Un tag può essere stato eliminato, o spostato.
        absent.retain(|name, target| tags.new.get(name).is_some_and(|tag| tag.target == *target));
        let unknown = tags.new.iter();
        let unknown = unknown.filter(|(name, _)| !absent.contains_key(*name));
        let unknown: Vec<_> = unknown.collect();
        let targets: BTreeSet<_> = unknown.iter().map(|(_, tag)| tag.target).collect();
        // Di quelli appena arrivati si sa già.
        let (mut present, waiting): (BTreeSet<_>, BTreeSet<_>) = targets
            .into_iter()
            .partition(|target| look.arrived.contains(target));
        let mut waiting: Vec<_> = waiting.into_iter().collect();
        // In un ordine che nessuno può prevedere: chi ne crea migliaia non può farli passare sempre davanti agli altri.
        let chance = RandomState::new();
        waiting.sort_by_cached_key(|target| chance.hash_one(target));
        let mut looked = BTreeSet::new();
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
        look.learned.remember_absent_tags(absent);
        Ok(present)
    }

    /// Sono arrivati dei commit, e fra loro possono esserci quelli di tag che finora mancavano: si guarda di nuovo.
    pub(super) async fn note_arrived(
        &self,
        look: &mut Look,
        new: &BTreeSet<ObjectId>,
    ) -> Result<(), GitError> {
        look.arrived.clone_from(new);
        let names = self.network.names();
        // Leggerli tutti può costare: si fa solo se qualcuno li aspetta.
        if new.is_empty() || !names.has_absent_tags(self.repository) {
            return Ok(());
        }
        let known = self.network.known().branches_of(self.remote);
        let known = known.map(|(_, object)| object);
        let arrived = read_arrived(self.git.reader(), self.repository, new, known).await?;
        names.look_again_for_tags(self.repository, &arrived);
        look.learned.look_again_for_tags(&arrived);
        look.arrived.extend(arrived);
        Ok(())
    }
}

/// Lo stesso, per commit arrivati senza chiedere i tag: li può volere uno di un remoto qualunque.
pub(super) async fn note_commits(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    network: &Network,
    new: &BTreeSet<ObjectId>,
) {
    let names = network.names();
    if new.is_empty() || !names.has_absent_tags(repository) {
        return;
    }
    let known = network.known().all().map(|(_, object)| object);
    match read_arrived(git.reader(), repository, new, known).await {
        Ok(arrived) => names.look_again_for_tags(repository, &arrived),
        Err(error) => tracing::warn!(%error, "some tags may wait for a long time"),
    }
}
