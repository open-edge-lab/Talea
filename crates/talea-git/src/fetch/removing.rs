//! Togliere dei branch di un remoto da quelli che si vedono qui, senza perdere né i commit né la loro storia.

use std::collections::{BTreeMap, BTreeSet};

use super::displaced::{Displaced, Remains};
use super::download::{Download, Look};
use super::rules::FetchRules;
use crate::error::GitError;
use crate::known_references::{KnownReferences, REMOTES};
use crate::object_id::ObjectId;
use crate::reference_changes::ReferenceChange;
use crate::reference_logs::{put_log_back, read_log, remove_log};
use crate::remote_names::blocks_others;

/// Che cosa non deve più vedersi.
#[derive(Debug, Default)]
pub(super) struct Leaving<'a> {
    pub displaced: Vec<Displaced<'a>>,
    /// Branch che hanno già perso il loro posto, e dove si trovavano.
    pub overwritten: Vec<(String, ObjectId)>,
}

/// Ciò che resta dopo aver tolto dei branch.
#[derive(Debug, Default)]
pub(super) struct Removal {
    /// Nomi nuovi che ricordano dei commit, come `topic-1a2b3c4`, e dove portano.
    pub traces: BTreeMap<String, ObjectId>,
    /// Branch da riscrivere subito, con il nome che hanno nel remoto: la loro storia li aspetta.
    pub rewriting: BTreeSet<String>,
    /// I posti dei branch che domani possono portare altrove.
    pub moving: BTreeSet<String>,
}

impl Download<'_> {
    pub(super) async fn remove(
        &self,
        leaving: &Leaving<'_>,
        here: &KnownReferences,
        look: &Look,
        rules: &FetchRules,
    ) -> Result<Removal, GitError> {
        let start = self.start_of_names();
        let moving = look.moving(rules);
        let (traces, staying) = self.leave_traces(leaving, here, look, &moving).await?;
        let leaving = leaving.displaced.iter();
        let leaving = leaving.filter(|branch| !staying.contains(branch.name));
        let mut logs = BTreeMap::new();
        for branch in leaving.clone().filter(|it| it.remains == Remains::History) {
            let Some(owner) = look.learned.owner_at(branch.name) else {
                continue;
            };
            match read_log(self.repository, &format!("{start}{}", branch.name)) {
                Ok(Some(log)) => {
                    logs.insert(owner.name.clone(), log);
                }
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "the history of a branch is lost"),
            }
        }
        // Finché ci sono i primi, degli altri non se ne può togliere nessuno.
        let (first, then): (Vec<_>, Vec<_>) = leaving.partition(|it| blocks_others(it.name));
        for group in [first, then] {
            let changes = group.iter().map(|branch| ReferenceChange::Remove {
                name: format!("{start}{}", branch.name),
            });
            self.change(changes.collect()).await;
        }
        for (name, log) in &logs {
            let put_back = put_log_back(self.repository, &format!("{start}{name}"), log);
            if let Err(error) = put_back {
                tracing::warn!(%error, "the history of a branch is lost");
            }
        }
        Ok(Removal {
            traces,
            rewriting: logs.into_keys().collect(),
            moving,
        })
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
