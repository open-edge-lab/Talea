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
use crate::remote_names::blocks_others;
use crate::work_file::folded;

/// Ciò che resta dopo aver tolto dei branch.
#[derive(Debug, Default)]
pub(super) struct Removal {
    /// Nomi nuovi che ricordano dei commit, come `topic-1a2b3c4`, e dove portano.
    pub traces: BTreeMap<String, ObjectId>,
    /// Branch da riscrivere subito, con il nome che hanno nel remoto: la loro storia li aspetta.
    pub rewriting: BTreeSet<String>,
}

impl Download<'_> {
    pub(super) async fn remove(
        &self,
        displaced: &[Displaced<'_>],
        here: &KnownReferences,
        look: &Look,
    ) -> Result<Removal, GitError> {
        let start = self.start_of_names();
        let (traces, staying) = self.leave_traces(displaced, here, look).await?;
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

    /// Toglie i nomi nuovi di cui non c'è più bisogno, perché a quei commit ora porta un branch appena scritto.
    pub(super) async fn drop_useless(
        &self,
        traces: &BTreeMap<String, ObjectId>,
    ) -> Result<(), GitError> {
        let start = self.start_of_names();
        let own: BTreeSet<_> = traces.keys().map(|name| format!("{start}{name}")).collect();
        let needed = self.find_last(traces.values().copied(), &own).await?;
        let useless = traces.iter().filter(|(_, object)| !needed.contains(object));
        let changes = useless.map(|(name, _)| ReferenceChange::Remove {
            name: format!("{start}{name}"),
        });
        self.change(changes.collect()).await;
        Ok(())
    }

    /// Scrive un nome nuovo per ognuno che è l'ultimo a portare a qualche commit. Restituisce anche chi deve restare
    /// dov'è, perché non ci si è riusciti.
    async fn leave_traces<'b>(
        &self,
        displaced: &[Displaced<'b>],
        here: &KnownReferences,
        look: &Look,
    ) -> Result<(BTreeMap<String, ObjectId>, BTreeSet<&'b str>), GitError> {
        let start = self.start_of_names();
        let candidates = displaced.iter().filter(|it| it.remains == Remains::Trace);
        let candidates: Vec<_> = candidates.collect();
        if candidates.is_empty() {
            return Ok(Default::default());
        }
        let leaving = displaced.iter();
        let leaving = leaving.map(|branch| format!("{start}{}", branch.name));
        // Non basta che un commit si trovi anche in un branch del remoto: può essere uno che qui non si può scrivere.
        let objects = candidates.iter().map(|branch| branch.object);
        let last = self.find_last(objects, &leaving.collect()).await?;
        let mut taken: BTreeMap<_, _> = here
            .branches_of(self.remote)
            .map(|(name, object)| (folded(name), Some(object)))
            .chain(look.listed.names().map(|name| (folded(name), None)))
            .collect();
        let last = candidates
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
        let unwritten = self.change(changes.collect()).await;
        let (failed, written): (Vec<_>, Vec<_>) = traces.into_iter().partition(|(trace, _)| {
            unwritten
                .all()
                .any(|it| it.name()[start.len()..] == **trace)
        });
        let written = written.into_iter();
        Ok((
            written
                .map(|(trace, branch)| (trace, branch.object))
                .collect(),
            failed.into_iter().map(|(_, branch)| branch.name).collect(),
        ))
    }

    /// Fra questi, quelli che non si raggiungerebbero più da nessuna parte senza i nomi `leaving`, che sono completi.
    async fn find_last(
        &self,
        objects: impl Iterator<Item = ObjectId>,
        leaving: &BTreeSet<String>,
    ) -> Result<BTreeSet<ObjectId>, GitError> {
        let (git, repository) = (self.git.reader(), self.repository);
        let all = KnownReferences::read(git, repository, &["refs/"]).await?;
        let is_lasting = |name: &str| {
            // I primi spariscono da soli, il secondo cambia di continuo.
            !name.starts_with("refs/talea/") && name != "refs/stash" && !leaving.contains(name)
        };
        let staying = all.all().filter(|(name, _)| is_lasting(name));
        let staying = staying.map(|(_, object)| object);
        read_unreachable(git, repository, &objects.collect(), staying).await
    }

    /// Come cominciano i nomi completi dei branch di questo remoto.
    pub(super) fn start_of_names(&self) -> String {
        format!("{REMOTES}{}/", self.remote)
    }
}

/// Un nome che non ha nessuno, né qui né nel remoto, e che non è nemmeno una cartella. Niente se quella traccia c'è
/// già.
fn name_trace(
    branch: &Displaced<'_>,
    taken: &mut BTreeMap<String, Option<ObjectId>>,
) -> Option<String> {
    /// Uno più lungo può non starci.
    const LONGEST: usize = 60;
    let commit: String = branch.object.to_string().chars().take(7).collect();
    let name = branch.name.replace('/', "-");
    let name: String = name.chars().take(LONGEST).collect();
    let first = format!("{name}-{commit}");
    let others = (2..).map(|number| format!("{first}-{number}"));
    for name in [first.clone()].into_iter().chain(others) {
        let place = folded(&name);
        match taken.get(&place) {
            Some(object) if *object == Some(branch.object) => return None,
            Some(_) => {}
            None => {
                let folder = format!("{place}/");
                let next = taken.range(folder.clone()..).next();
                if next.is_none_or(|(place, _)| !place.starts_with(&folder)) {
                    taken.insert(place, Some(branch.object));
                    return Some(name);
                }
            }
        }
    }
    None
}
