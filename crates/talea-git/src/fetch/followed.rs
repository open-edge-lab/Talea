//! Scaricare il branch che se ne segue uno, e sapere con certezza a che commit si trova.
//!
//! Il riferimento che lo ricorda qui non basta: dove il sistema non distingue le maiuscole `origin/Main` e
//! `origin/main` sono lo stesso file, e chi può creare il primo riscriverebbe il secondo. Unendolo arriverebbero dei
//! commit che nessuno ha rivisto.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use talea_core::{CommitId, RepositoryLayout};

use super::download::{Download, Wanted};
use super::{COMMAND, fetch};
use crate::error::GitError;
use crate::following::Followed;
use crate::named_references::NamedReference;
use crate::network_failure::network_failure;
use crate::runner::{ChangingGit, Network};

/// Inizio dei nomi con cui si legge dove si trova un branch: segue il momento, e una parte a caso.
const PLACES: &str = "refs/talea/arrived-";

/// Un posto rimasto da così tanto non serve più a nessuno: Talea si è chiusa prima di toglierlo.
const LASTING: Duration = Duration::from_hours(24);

/// Dove si trova adesso un branch appena scaricato.
#[derive(Debug)]
pub struct Arrived {
    pub commit: CommitId,
    /// Un riferimento tutto suo, che nessun altro branch può riscrivere. Serve solo a leggerlo.
    place: NamedReference,
}

impl Arrived {
    /// Toglie il riferimento: il commit è già anche fra i branch del remoto. Con lui se ne vanno quelli rimasti da
    /// un'altra volta.
    pub async fn forget_place(
        self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
    ) -> Result<(), GitError> {
        let old = read_old_places(git, repository).await?;
        for place in old.into_iter().chain([self.place]) {
            let nothing = NamedReference::missing(place.name.clone());
            nothing.restore(git, repository, &place).await?;
        }
        Ok(())
    }
}

async fn read_old_places(
    git: &ChangingGit,
    repository: &RepositoryLayout,
) -> Result<Vec<NamedReference>, GitError> {
    // Uno che è solo il nome di un altro non l'ha creato Talea: eliminandolo sparirebbe quello.
    let format = "--format=%(objectname) %(refname) %(symref)";
    let pattern = format!("{PLACES}*");
    let listing = git
        .reader()
        .reading(repository, "for-each-ref", [format, &pattern]);
    let listed = listing.output().await?;
    let now = seconds_since_epoch();
    let is_old = |name: &str| {
        let begun = name.strip_prefix(PLACES)?.split_once('-')?.0.parse().ok()?;
        Some(now.saturating_sub(begun) > LASTING.as_secs())
    };
    let old = String::from_utf8_lossy(&listed);
    let old = old.lines().filter_map(|line| {
        let (commit, name) = line.strip_suffix(' ')?.split_once(' ')?;
        let commit = CommitId::parse(commit)?;
        is_old(name)?.then(|| NamedReference::at(name.to_owned(), commit))
    });
    Ok(old.collect())
}

fn seconds_since_epoch() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs())
}

/// Come [`fetch`], e dice a che commit si trova adesso il branch seguito. Niente se nel remoto non c'è.
pub async fn fetch_followed(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    followed: &Followed,
    network: &Network,
) -> Result<Option<Arrived>, GitError> {
    // Chi ha preparato il repository non deve poterlo indovinare: un riferimento può essere solo il nome di un altro.
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|error| GitError::Start(std::io::Error::other(error)))?;
    let (now, random) = (seconds_since_epoch(), u128::from_ne_bytes(random));
    let place = format!("{PLACES}{now}-{random:032x}");
    let download = Download {
        git,
        repository,
        remote,
        network,
    };
    let wanted = Wanted {
        also: Some((&followed.reference, &place)),
        ..Wanted::default()
    };
    let answer = download.run(wanted).await?;
    if answer.git_says("couldn't find remote ref") {
        // Così si è fermato prima di scaricare il resto.
        fetch(git, repository, remote, network).await?;
        return Ok(None);
    }
    let tracking = &followed.tracking;
    let names = [place, tracking.full_name()];
    let [place, known] = NamedReference::read_both(git.reader(), repository, names).await?;
    let is_whole = answer.exit_code == Some(0);
    let Some(commit) = place.commit() else {
        return if is_whole {
            Ok(None)
        } else {
            Err(network_failure(answer, COMMAND))
        };
    };
    if !is_whole {
        // Quello che serve è arrivato: gli altri si aggiorneranno la prossima volta.
        tracing::warn!("some branches of the remote could not be updated");
    }
    let is_left_out = network.namesakes().leave_out(remote, &followed.reference);
    if known.exists() && known.commit() != Some(commit) && !is_left_out {
        // Così ciò che si vede fra i branch del remoto è quello che si sta per unire.
        tracing::warn!(%tracking, "for this system another branch of the remote has the same name");
        let own = NamedReference::at(known.name.clone(), commit);
        own.restore(git, repository, &known).await?;
    }
    Ok(Some(Arrived { commit, place }))
}
