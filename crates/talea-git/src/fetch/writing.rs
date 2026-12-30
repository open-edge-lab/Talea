//! Scrivere i nomi dei branch e dei tag appena scaricati.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::WhyLeftOut;

use super::displaced::{Displaced, Knowledge};
use super::download::{Download, Look};
use super::rules::FetchRules;
use super::tags::ChosenTags;
use crate::error::GitError;
use crate::known_commits::read_unreachable;
use crate::known_references::{KnownReferences, REMOTES, TAGS};
use crate::object_id::ObjectId;
use crate::reference_changes::{ReferenceChange, change_references};
use crate::work_file::{IS_CASE_IGNORED, folded};

/// Nomi che non si sono potuti scrivere, e perché.
struct Unwritten {
    names: Vec<String>,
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
        if !displaced.is_empty() {
            self.remove(&displaced, &here, &look).await?;
            here = self.read_now().await?;
        }
        // Prima di scriverli: se ci si ferma a metà si sa già come si chiamano.
        let mut learned = look.learned.clone();
        learned.leave_out_tags(tags.left_out.clone());
        let names = self.network.names();
        names.change(self.repository, self.remote, |known| {
            known.clone_from(&learned);
        });
        let branches = self.write_branches(&look, &here).await;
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
        let shown = here.branches_of(self.remote);
        let shown: BTreeMap<_, _> = shown.map(|(name, object)| (folded(name), object)).collect();
        for name in branches.names {
            let target = look.listed.commit_of(&name).map(ObjectId::of_commit);
            if shown.get(&folded(&name)).copied() != target {
                learned.is_not_written(&name);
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

    async fn write_branches(&self, look: &Look, here: &KnownReferences) -> Unwritten {
        let start = format!("{REMOTES}{}/", self.remote);
        let shown = here.branches_of(self.remote);
        let shown: BTreeMap<_, _> = shown.map(|(name, object)| (folded(name), object)).collect();
        let changes = look.targets().filter_map(|(name, commit)| {
            let (place, to) = (format!("{start}{name}"), ObjectId::of_commit(commit));
            match shown.get(&folded(name)) {
                Some(from) if *from == to => None,
                Some(from) => Some(ReferenceChange::Move {
                    name: place,
                    from: *from,
                    to,
                }),
                None => Some(ReferenceChange::Create { name: place, to }),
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

    /// Toglie dei branch da quelli che si vedono qui. Se uno era l'ultima traccia di qualche commit ne resta un altro,
    /// come `topic-1a2b3c4`.
    async fn remove(
        &self,
        displaced: &[Displaced<'_>],
        here: &KnownReferences,
        look: &Look,
    ) -> Result<(), GitError> {
        let start = format!("{REMOTES}{}/", self.remote);
        let in_remote: BTreeSet<_> = look.listed.commits().collect();
        let may_be_last = displaced.iter().filter(|branch| {
            let commit = branch.object.as_commit();
            branch.keeps_trace && !in_remote.contains(&commit)
        });
        let may_be_last: Vec<_> = may_be_last.collect();
        let mut staying = BTreeSet::new();
        if !may_be_last.is_empty() {
            let leaving = displaced
                .iter()
                .map(|branch| format!("{start}{}", branch.name));
            let last = self
                .find_last_traces(&may_be_last, &leaving.collect(), look)
                .await?;
            let mut taken: BTreeMap<_, _> = here
                .branches_of(self.remote)
                .map(|(name, object)| (folded(name), Some(object)))
                .chain(look.listed.names().map(|name| (folded(name), None)))
                .collect();
            let mut traces = Vec::new();
            for branch in may_be_last {
                if !last.contains(&branch.object) {
                    continue;
                }
                let Some(trace) = name_trace(branch, &mut taken) else {
                    continue;
                };
                traces.push((trace, branch));
            }
            let changes = traces
                .iter()
                .map(|(trace, branch)| ReferenceChange::Create {
                    name: format!("{start}{trace}"),
                    to: branch.object,
                });
            let failed = self.change(changes.collect(), &start).await.names;
            // Senza la sua traccia quel branch resta dov'è.
            let kept = traces.iter().filter(|(trace, _)| failed.contains(trace));
            staying = kept.map(|(_, branch)| branch.name).collect();
        }
        let leaving = displaced
            .iter()
            .filter(|branch| !staying.contains(branch.name));
        let changes = leaving.map(|branch| ReferenceChange::Remove {
            name: format!("{start}{}", branch.name),
        });
        // Se uno non si può togliere resta dov'è, e chi ne vuole il posto non lo si potrà scrivere.
        self.change(changes.collect(), &start).await;
        Ok(())
    }

    /// Fra questi, quelli i cui commit poi non si raggiungerebbero più da nessuna parte. `leaving` sono i nomi completi
    /// di tutti quelli che se ne vanno.
    async fn find_last_traces(
        &self,
        branches: &[&Displaced<'_>],
        leaving: &BTreeSet<String>,
        look: &Look,
    ) -> Result<BTreeSet<ObjectId>, GitError> {
        let (git, repository) = (self.git.reader(), self.repository);
        let all = KnownReferences::read(git, repository, &["refs/"]).await?;
        let is_lasting = |name: &str| {
            // I primi spariscono da soli, il secondo cambia di continuo.
            !name.starts_with("refs/talea/") && name != "refs/stash" && !leaving.contains(name)
        };
        let staying = all.all().filter(|(name, _)| is_lasting(name));
        let staying = staying.map(|(_, object)| object);
        let arriving = look
            .targets()
            .map(|(_, commit)| ObjectId::of_commit(commit));
        let wanted = branches.iter().map(|branch| branch.object).collect();
        read_unreachable(git, repository, &wanted, staying.chain(arriving)).await
    }

    /// `start` è l'inizio dei nomi, che nella risposta non c'è.
    async fn change(&self, changes: Vec<ReferenceChange>, start: &str) -> Unwritten {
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

/// Un nome che non ha nessuno, né qui né nel remoto. Niente se quella traccia c'è già.
fn name_trace(
    branch: &Displaced<'_>,
    taken: &mut BTreeMap<String, Option<ObjectId>>,
) -> Option<String> {
    let commit: String = branch.object.to_string().chars().take(7).collect();
    let first = format!("{}-{commit}", branch.name.replace('/', "-"));
    let others = (2..).map(|number| format!("{first}-{number}"));
    for name in [first.clone()].into_iter().chain(others) {
        match taken.get(&folded(&name)) {
            None => {
                taken.insert(folded(&name), Some(branch.object));
                return Some(name);
            }
            Some(object) if *object == Some(branch.object) => return None,
            Some(_) => {}
        }
    }
    None
}
