//! Scaricare un branch solo.

use talea_core::{CommitId, ReferenceName, RepositoryLayout};

use super::COMMAND;
use super::download::Download;
use super::places::{Arrived, new_place};
use crate::error::GitError;
use crate::known_references::REMOTES;
use crate::named_references::NamedReference;
use crate::network_failure::network_failure;
use crate::object_id::ObjectId;
use crate::remote_names::Room;
use crate::runner::{Answer, ChangingGit, Network};
use crate::work_file::folded;

/// Dice a che commit si trova adesso. Niente se nel remoto non c'è più.
pub async fn fetch_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    name: &ReferenceName,
    network: &Network,
) -> Result<Option<CommitId>, GitError> {
    let download = Download {
        git,
        repository,
        remote,
        network,
    };
    let there = format!("refs/heads/{name}");
    let Some(arrived) = download.fetch_one(&there, name.as_str()).await? else {
        return Ok(None);
    };
    let commit = arrived.commit;
    if let Err(error) = arrived.forget_place(git, repository).await {
        tracing::warn!(%error, "a reference of Talea was left behind");
    }
    Ok(Some(commit))
}

impl Download<'_> {
    /// `there` è il suo nome completo nel remoto, e `here` quello con cui si ricorda qui, fra i branch del remoto: lì
    /// si scrive solo se non si prende il posto di un altro. I tag arrivano con tutto il resto, dove li si sceglie.
    pub(super) async fn fetch_one(
        &self,
        there: &str,
        here: &str,
    ) -> Result<Option<Arrived>, GitError> {
        let place = new_place()?;
        let known = self
            .has_its_own_place(here)
            .then(|| format!("{REMOTES}{}/{here}", self.remote));
        let mut answer = self.fetch_into(there, &place, known.as_deref()).await?;
        if answer.git_says("couldn't find remote ref") {
            return Ok(None);
        }
        let (git, repository) = (self.git.reader(), self.repository);
        let mut arrived = NamedReference::read(git, repository, place.clone()).await?;
        let is_known = known.is_some() && answer.exit_code == Some(0);
        // Dopo 1 e -1 i commit ci sono, ma non si è potuto scrivere un nome: con le versioni recenti nemmeno l'altro.
        let has_given_up = matches!(answer.exit_code, Some(1 | -1 | 255));
        if !arrived.exists() && has_given_up && known.is_some() {
            answer = self.fetch_into(there, &place, None).await?;
            arrived = NamedReference::read(git, repository, place.clone()).await?;
        }
        let Some(object) = arrived.target() else {
            return Err(network_failure(answer, COMMAND));
        };
        if is_known && there.strip_prefix("refs/heads/") == Some(here) {
            self.note_arrival(here, object).await;
        }
        Ok(Some(Arrived::at(place, object)))
    }

    /// Da adesso si sa che qui si trova lì, e che sono arrivati dei commit.
    async fn note_arrival(&self, name: &str, object: ObjectId) {
        let names = self.network.names();
        names.own(self.repository, self.remote, name, object.as_commit());
        let mut learned = names.of(self.repository, self.remote).unwrap_or_default();
        let new = [object].into();
        match self.look_again_for_tags(&mut learned, &new).await {
            Ok(()) => names.change(self.repository, self.remote, |known| {
                known.keep_tags_of(&learned);
            }),
            Err(error) => tracing::warn!(%error, "some tags may wait for a long time"),
        }
    }

    async fn fetch_into(
        &self,
        there: &str,
        place: &str,
        known: Option<&str>,
    ) -> Result<Answer, GitError> {
        let places = [Some(place), known].into_iter().flatten();
        let rules = places.map(|place| format!("+{there}:{place}"));
        let fixed = [
            "--progress",
            "--no-write-fetch-head",
            "--no-tags",
            "--refmap=",
            "--end-of-options",
            self.remote,
        ];
        let arguments = fixed.map(str::to_owned).into_iter().chain(rules);
        let change = self.git.change(self.repository, COMMAND, arguments);
        change.over(self.network).answer().await
    }

    /// Vero se ricordandolo qui non si prende il posto di un altro.
    fn has_its_own_place(&self, name: &str) -> bool {
        let learned = self.network.names().of(self.repository, self.remote);
        let learned = learned.unwrap_or_default();
        if let Some(owner) = learned.owner_at(name) {
            return owner.name == name;
        }
        let mut here = self.network.known().branches_of(self.remote);
        let is_free = here.all(|(other, _)| other == name || folded(other) != folded(name));
        let room = Room::for_branches(self.repository, self.remote, true);
        is_free && !learned.has_rivals(name) && room.refuses(name).is_none()
    }
}
