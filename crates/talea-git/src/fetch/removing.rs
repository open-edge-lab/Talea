//! Togliere dei branch di un remoto da quelli che si vedono qui, senza perdere né i commit né la loro storia.

use std::collections::{BTreeMap, BTreeSet};

use super::displaced::{Displaced, Remains};
use super::download::{Download, Look};
use crate::error::GitError;
use crate::known_commits::read_unreachable;
use crate::known_references::{KnownReferences, REMOTES};
use crate::object_id::ObjectId;
use crate::reference_changes::ReferenceChange;
use crate::reference_logs::{put_log_back, read_log, remove_log};
use crate::work_file::folded;

impl Download<'_> {
    /// Se uno era l'ultima traccia di qualche commit ne resta un altro, come `topic-1a2b3c4`. Restituisce quelli da
    /// riscrivere subito, con il nome che hanno nel remoto: la loro storia li aspetta.
    pub(super) async fn remove(
        &self,
        displaced: &[Displaced<'_>],
        here: &KnownReferences,
        look: &Look,
    ) -> Result<BTreeSet<String>, GitError> {
        let start = self.start_of_names();
        let staying = self.leave_traces(displaced, here, look).await?;
        let leaving = displaced
            .iter()
            .filter(|branch| !staying.contains(branch.name));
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
        let changes = leaving.map(|branch| ReferenceChange::Remove {
            name: format!("{start}{}", branch.name),
        });
        // Se uno non si può togliere resta dov'è, e chi ne vuole il posto non lo si potrà scrivere.
        self.change(changes.collect(), &start).await;
        for (name, log) in &logs {
            let put_back = put_log_back(self.repository, &format!("{start}{name}"), log);
            if let Err(error) = put_back {
                tracing::warn!(%error, "the history of a branch is lost");
            }
        }
        Ok(logs.into_keys().collect())
    }

    /// Di chi non si è potuto riscrivere.
    pub(super) fn forget_logs<'n>(&self, names: impl Iterator<Item = &'n String>) {
        let start = self.start_of_names();
        for name in names {
            if let Err(error) = remove_log(self.repository, &format!("{start}{name}")) {
                tracing::warn!(%error, "the history of a branch that is gone was left behind");
            }
        }
    }

    /// Restituisce chi deve restare dov'è, perché non si è potuto scrivere il nome che lo ricorda.
    async fn leave_traces<'b>(
        &self,
        displaced: &[Displaced<'b>],
        here: &KnownReferences,
        look: &Look,
    ) -> Result<BTreeSet<&'b str>, GitError> {
        let start = self.start_of_names();
        let in_remote: BTreeSet<_> = look.listed.commits().collect();
        let may_be_last = displaced.iter().filter(|branch| {
            let commit = branch.object.as_commit();
            branch.remains == Remains::Trace && !in_remote.contains(&commit)
        });
        let may_be_last: Vec<_> = may_be_last.collect();
        if may_be_last.is_empty() {
            return Ok(BTreeSet::new());
        }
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
        let last = may_be_last
            .into_iter()
            .filter(|branch| last.contains(&branch.object));
        let traces = last.filter_map(|branch| Some((name_trace(branch, &mut taken)?, branch)));
        let traces: Vec<_> = traces.collect();
        let changes = traces
            .iter()
            .map(|(trace, branch)| ReferenceChange::Create {
                name: format!("{start}{trace}"),
                to: branch.object,
            });
        let failed = self.change(changes.collect(), &start).await.names;
        let staying = traces.iter().filter(|(trace, _)| failed.contains(trace));
        Ok(staying.map(|(_, branch)| branch.name).collect())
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

    /// Come cominciano i nomi completi dei branch di questo remoto.
    pub(super) fn start_of_names(&self) -> String {
        format!("{REMOTES}{}/", self.remote)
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
