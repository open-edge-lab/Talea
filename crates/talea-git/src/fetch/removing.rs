//! Togliere dei branch di un remoto da quelli che si vedono qui, senza perdere né i commit né la loro storia.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use super::displaced::{Displaced, Remains};
use super::download::{Download, Look};
use crate::error::GitError;
use crate::known_references::REMOTES;
use crate::object_id::ObjectId;
use crate::reference_changes::ReferenceChange;
use crate::reference_logs::{put_log_back, read_log, read_steps_since, remove_log};
use crate::remote_names::lock_depth;

/// Che cosa non deve più vedersi.
#[derive(Debug, Default)]
pub(super) struct Leaving<'a> {
    pub displaced: Vec<Displaced<'a>>,
    pub overwritten: Vec<Overwritten>,
}

/// Un branch al cui posto un altro programma ha già scritto altro.
#[derive(Debug)]
pub(super) struct Overwritten {
    pub name: String,
    /// Dove lo aveva visto Talea, e dove si è trovato dopo.
    commits: BTreeSet<ObjectId>,
    /// L'ultimo posto in cui era di certo lui.
    pub last: ObjectId,
}

impl Leaving<'_> {
    pub fn is_empty(&self) -> bool {
        self.displaced.is_empty() && self.overwritten.is_empty()
    }
}

impl Download<'_> {
    /// `seen` è dove lo aveva visto Talea.
    pub(super) fn read_overwritten(&self, name: &str, seen: ObjectId) -> Overwritten {
        let full = format!("{}{name}", self.start_of_names());
        let steps = read_steps_since(self.repository, &full, seen);
        let sent = steps.iter().rev().find(|step| step.is_sent);
        Overwritten {
            name: name.to_owned(),
            last: sent.map_or(seen, |step| step.to),
            commits: steps.iter().map(|step| step.to).chain([seen]).collect(),
        }
    }

    /// Restituisce i branch da riscrivere subito, con il nome che hanno nel remoto: la loro storia li aspetta.
    pub(super) async fn remove(
        &self,
        leaving: &Leaving<'_>,
        look: &Look,
    ) -> Result<BTreeSet<String>, GitError> {
        let start = self.start_of_names();
        let Leaving {
            displaced,
            overwritten,
        } = leaving;
        let commits = displaced.iter().filter(|it| it.remains == Remains::Commits);
        let commits = commits.map(|branch| branch.object);
        let before = overwritten.iter().flat_map(|branch| &branch.commits);
        let commits = commits.chain(before.copied());
        let unkept = self.keep(commits.collect()).await?;
        // Chi porta a dei commit che non si è riusciti a tenere resta dov'è.
        let displaced = displaced.iter();
        let displaced =
            displaced.filter(|it| it.remains != Remains::Commits || !unkept.contains(&it.object));
        let mut logs = BTreeMap::new();
        // Finché c'è `main.LOCK` non si può togliere `main`, e finché c'è `main.LOCK.LOCK` nemmeno il primo.
        let mut groups: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for branch in displaced {
            let name = format!("{start}{}", branch.name);
            let owner = look.learned.owner_at(branch.name);
            if let Some(owner) = owner.filter(|_| branch.remains == Remains::History) {
                match read_log(self.repository, &name) {
                    Ok(Some(log)) => {
                        logs.insert(owner.name.clone(), log);
                    }
                    Ok(None) => {}
                    Err(error) => tracing::warn!(%error, "the history of a branch is lost"),
                }
            }
            let depth = Reverse(lock_depth(branch.name));
            let group = groups.entry(depth).or_default();
            group.push(ReferenceChange::Remove { name });
        }
        for changes in groups.into_values() {
            self.change(changes).await;
        }
        for (name, log) in &logs {
            let put_back = put_log_back(self.repository, &format!("{start}{name}"), log);
            if let Err(error) = put_back {
                tracing::warn!(%error, "the history of a branch is lost");
            }
        }
        Ok(logs.into_keys().collect())
    }

    /// Di chi non si è potuto riscrivere.
    pub(super) fn forget_logs<'n>(&self, names: impl Iterator<Item = &'n str>) {
        let start = self.start_of_names();
        for name in names {
            if let Err(error) = remove_log(self.repository, &format!("{start}{name}")) {
                tracing::warn!(%error, "the history of a branch that is gone was left behind");
            }
        }
    }

    /// Come cominciano i nomi completi dei branch di questo remoto.
    pub(super) fn start_of_names(&self) -> String {
        format!("{REMOTES}{}/", self.remote)
    }
}
