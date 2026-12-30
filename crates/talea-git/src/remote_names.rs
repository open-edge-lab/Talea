//! Come si chiamano davvero i branch di ogni remoto, e quali qui non si possono ricordare.
//!
//! Per git un branch di un remoto è un file con il suo nome. Su Windows e macOS `Main` e `main` sono lo stesso file, e
//! una cartella resta scritta come la prima volta: `release/1.0` si può vedere come `Release/1.0`. Chiunque possa
//! creare un branch potrebbe così far passare i suoi commit per quelli di un altro. Perciò il nome che si vede e che si
//! segue è quello che dice il remoto, e quando non si sa di chi sia un posto non si scarica nessuno.

mod deciding;
mod learned;
mod storing;
mod tags;
mod writable;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::{
    AnyBranch, CommitId, LeftOutName, ReferenceName, RemoteBranch, RepositoryLayout, WhyLeftOut,
};

pub(crate) use self::deciding::Evidence;
pub(crate) use self::learned::{Learned, Owner};
use self::storing::Stamp;
pub use self::writable::is_forbidden_here;
pub(crate) use self::writable::{Room, blocks_others, refuse_forbidden};
use crate::error::GitError;
use crate::known_references::{KnownReferences, REMOTES};
use crate::named_references::NamedReference;
use crate::object_id::ObjectId;
use crate::push::Push;
use crate::runner::Git;
use crate::work_file::{IS_CASE_IGNORED, folded};

/// Ciò che si sa dei branch di ogni remoto. Resta su disco: anche senza rete si segue il branch giusto.
#[derive(Debug, Default)]
pub struct RemoteNames(Mutex<Remembered>);

#[derive(Debug, Default)]
struct Remembered {
    remotes: BTreeMap<String, Learned>,
    /// Quando è stato scritto ciò che si è letto. Niente finché non si è letto nulla.
    stamp: Option<Stamp>,
}

impl RemoteNames {
    /// Dà a ogni branch il nome che ha nel remoto. Quelli contesi non si mostrano: non si sa di chi siano.
    pub fn spell(&self, repository: &RepositoryLayout, branches: &mut Vec<RemoteBranch>) {
        if !IS_CASE_IGNORED {
            return;
        }
        let known = self.open(repository);
        for (remote, learned) in &known.remotes {
            let own = branches.iter().filter(|branch| branch.remote == *remote);
            let names: Vec<_> = own.map(|branch| branch.name.as_str()).collect();
            let mut spelled = learned.spell(&names).into_iter();
            branches.retain_mut(|branch| {
                if branch.remote != *remote {
                    return true;
                }
                let name = spelled.next().flatten();
                let is_shown = name.is_some();
                branch.name = name.unwrap_or_default();
                is_shown
            });
        }
    }

    /// Un branch, se l'utente lo vede con questo nome. Quello di un remoto non c'è, se nel suo posto se ne vede un
    /// altro che per il disco è lo stesso file: chiedendolo a git si otterrebbe quello.
    pub async fn find(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        branch: &AnyBranch,
    ) -> Result<NamedReference, GitError> {
        match branch {
            AnyBranch::Local { .. } => {
                NamedReference::read(git, repository, branch.full_name()).await
            }
            AnyBranch::Remote { remote, name } => {
                self.find_in(git, repository, remote.as_str(), name).await
            }
        }
    }

    /// Come [`Self::find`], per un branch di un remoto.
    pub async fn find_in(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        remote: &str,
        name: &ReferenceName,
    ) -> Result<NamedReference, GitError> {
        let folder = format!("{REMOTES}{remote}");
        let full = format!("{folder}/{name}");
        if !IS_CASE_IGNORED {
            return NamedReference::read(git, repository, full).await;
        }
        let listed = KnownReferences::read(git, repository, &[&folder]).await?;
        let (names, objects): (Vec<_>, Vec<_>) = listed.branches_of(remote).unzip();
        let spelled = self.of(repository, remote).unwrap_or_default();
        let mut shown = spelled.spell(&names).into_iter().zip(objects);
        let found = shown.find(|(shown, _)| shown.as_deref() == Some(name.as_str()));
        Ok(match found {
            Some((_, object)) => NamedReference::to(full, object),
            None => NamedReference::missing(full),
        })
    }

    /// Un branch che l'utente ha appena inviato: quel nome lo ha scelto lui, e se nel remoto ce n'è uno che gli
    /// somiglia il suo è questo. Vale solo se git è riuscito a scriverlo anche qui: se no nel suo posto può esserci
    /// ancora l'altro.
    pub async fn remember_sent(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        remote: &str,
        push: &Push,
    ) -> Result<(), GitError> {
        let Some((source, name)) = push.followed_branch().filter(|_| IS_CASE_IGNORED) else {
            return Ok(());
        };
        let folder = format!("{REMOTES}{remote}");
        let known = KnownReferences::read(git, repository, &[source, &folder]).await?;
        let here = known.places_of(remote).get(&folded(name)).copied();
        if let Some(sent) = here.filter(|_| here == known.get(source)) {
            self.own(repository, remote, name, sent.as_commit());
        }
        Ok(())
    }

    /// Un branch del remoto con proprio quel nome, che qui si trova a questo commit.
    pub(crate) fn own(
        &self,
        repository: &RepositoryLayout,
        remote: &str,
        name: &str,
        commit: CommitId,
    ) {
        if IS_CASE_IGNORED {
            self.change(repository, remote, |learned| {
                learned.own(name, Some(commit));
            });
        }
    }

    /// Vero se nel remoto quel branch si è trovato proprio lì. Dove il disco confonde due nomi non basta che lo ricordi
    /// git: dal terminale può averci messo l'altro.
    pub fn has_seen(
        &self,
        repository: &RepositoryLayout,
        branch: &AnyBranch,
        commit: CommitId,
    ) -> bool {
        let AnyBranch::Remote { remote, name } = branch else {
            return true;
        };
        let learned = || self.of(repository, remote.as_str());
        !IS_CASE_IGNORED || learned().is_some_and(|learned| learned.has_seen(name.as_str(), commit))
    }

    /// Un remoto ha cambiato nome, e i suoi branch sono gli stessi.
    pub fn rename(&self, repository: &RepositoryLayout, from: &str, to: &str) {
        let known = self.of(repository, from).unwrap_or_default();
        self.change(repository, to, |learned| *learned = known);
        self.forget(repository, from);
    }

    /// Un remoto nuovo può avere il nome di uno di prima: con i suoi branch non c'entra.
    pub fn forget(&self, repository: &RepositoryLayout, remote: &str) {
        self.change(repository, remote, |learned| *learned = Learned::default());
    }

    /// Vero se di qualche tag, in un remoto qualsiasi, qui manca il commit.
    pub(crate) fn has_absent_tags(&self, repository: &RepositoryLayout) -> bool {
        let known = self.open(repository);
        let mut remotes = known.remotes.values();
        remotes.any(|learned| !learned.absent_tags().is_empty())
    }

    /// Sono arrivati dei commit: i tag che ci portano non mancano più, di qualunque remoto siano.
    pub(crate) fn look_again_for_tags(
        &self,
        repository: &RepositoryLayout,
        commits: &BTreeSet<ObjectId>,
    ) {
        let remotes: Vec<_> = self.open(repository).remotes.keys().cloned().collect();
        for remote in remotes {
            self.change(repository, &remote, |learned| {
                learned.look_again_for_tags(commits);
            });
        }
    }

    /// Ciò che non si scarica, da dire all'utente.
    pub fn left_out(&self, repository: &RepositoryLayout) -> Vec<LeftOutName> {
        let known = self.open(repository);
        let mut found = Vec::new();
        for (remote, learned) in &known.remotes {
            let name = |(name, why): (&String, &WhyLeftOut), is_tag| LeftOutName {
                remote: remote.clone(),
                name: name.clone(),
                is_tag,
                why: why.clone(),
            };
            found.extend(learned.left_out().iter().map(|it| name(it, false)));
            found.extend(learned.left_out_tags().iter().map(|it| name(it, true)));
        }
        found
    }

    /// Niente se di quel remoto non si sa ancora nulla.
    pub(crate) fn of(&self, repository: &RepositoryLayout, remote: &str) -> Option<Learned> {
        self.open(repository).remotes.get(remote).cloned()
    }

    pub(crate) fn change(
        &self,
        repository: &RepositoryLayout,
        remote: &str,
        change: impl FnOnce(&mut Learned),
    ) {
        let mut known = self.open(repository);
        let before = known.remotes.get(remote).cloned().unwrap_or_default();
        let mut learned = before.clone();
        change(&mut learned);
        if learned == before {
            return;
        }
        known.remotes.insert(remote.to_owned(), learned);
        match storing::write(repository, &known.remotes) {
            Ok(()) => known.stamp = Some(storing::read_stamp(repository)),
            // Finché Talea resta aperta si ricorda lo stesso. Poi lo chiederà di nuovo al remoto.
            Err(error) => tracing::warn!(%error, "the names of the remote branches were not saved"),
        }
    }

    /// Lo stesso repository può essere aperto in un'altra Talea, come il servizio mentre si usa la finestra: ciò che ha
    /// imparato lei vale anche qui.
    fn open(&self, repository: &RepositoryLayout) -> MutexGuard<'_, Remembered> {
        // Ogni voce si sostituisce tutta insieme.
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let stamp = Some(storing::read_stamp(repository));
        if known.stamp != stamp {
            known.remotes = storing::read(repository);
            known.stamp = stamp;
        }
        known
    }
}
