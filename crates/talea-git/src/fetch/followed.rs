//! Scaricare il branch che se ne segue uno, e sapere con certezza a che commit si trova.
//!
//! Il riferimento che lo ricorda qui non basta: dove il sistema non distingue le maiuscole `origin/Main` e `origin/main`
//! sono lo stesso file, e chi può creare il primo riscriverebbe il secondo. Unendolo arriverebbero dei commit che nessuno
//! ha rivisto.

use talea_core::{AnyBranch, CommitId, RepositoryLayout};

use super::{COMMAND, fetch, fetch_also};
use crate::error::GitError;
use crate::named_references::NamedReference;
use crate::network_failure::network_failure;
use crate::runner::{ChangingGit, Network};

/// Dove si trova adesso un branch appena scaricato.
#[derive(Debug)]
pub struct Arrived {
    pub commit: CommitId,
    /// Un riferimento tutto suo, che nessun altro branch può riscrivere. Serve solo a leggerlo.
    place: NamedReference,
}

impl Arrived {
    /// Toglie il riferimento: il commit è già anche fra i branch del remoto.
    pub async fn forget_place(
        self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
    ) -> Result<(), GitError> {
        let nothing = NamedReference::missing(self.place.name.clone());
        nothing.restore(git, repository, &self.place).await
    }
}

/// Come [`fetch`], e dice a che commit si trova adesso un branch, che qui ricorda `tracking`. Niente se nel remoto non c'è.
pub async fn fetch_followed(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    (name, tracking): (&str, &AnyBranch),
    network: &Network,
) -> Result<Option<Arrived>, GitError> {
    // Chi ha preparato il repository non deve poterlo indovinare: un riferimento può essere solo il nome di un altro.
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|error| GitError::Start(std::io::Error::other(error)))?;
    let place = format!("refs/talea/arrived-{:032x}", u128::from_ne_bytes(random));
    let also = (
        format!("remote.{remote}.fetch"),
        format!("+refs/heads/{name}:{place}"),
    );
    let answer = fetch_also(git, repository, remote, None, Some(&also), network).await?;
    if answer.git_says("couldn't find remote ref") {
        // Così si è fermato prima di scaricare il resto.
        fetch(git, repository, remote, network).await?;
        return Ok(None);
    }
    if answer.exit_code != Some(0) {
        return Err(network_failure(answer, COMMAND));
    }
    let names = [place, tracking.full_name()];
    let [place, known] = NamedReference::read_both(git.reader(), repository, names).await?;
    let Some(commit) = place.commit() else {
        return Ok(None);
    };
    if known.exists() && known.commit() != Some(commit) {
        // Così ciò che si vede fra i branch del remoto è quello che si sta per unire.
        tracing::warn!(%tracking, "for this system another branch of the remote has the same name");
        let own = NamedReference::at(known.name.clone(), commit);
        own.restore(git, repository, &known).await?;
    }
    Ok(Some(Arrived { commit, place }))
}
