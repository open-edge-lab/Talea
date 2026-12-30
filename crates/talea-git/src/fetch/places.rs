//! Riferimenti di Talea, con cui si legge a che commit si trova un branch appena scaricato.
//!
//! Quello che lo ricorda qui non basta: dove il sistema non distingue le maiuscole `origin/Main` e `origin/main` sono
//! lo stesso file, e chi può creare il primo riscriverebbe il secondo.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use talea_core::{CommitId, RepositoryLayout};

use crate::error::GitError;
use crate::known_references::KnownReferences;
use crate::named_references::NamedReference;
use crate::object_id::ObjectId;
use crate::runner::ChangingGit;

/// Inizio dei nomi: segue il momento, e una parte a caso.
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
    pub(super) fn at(place: String, object: ObjectId) -> Self {
        Self {
            commit: object.as_commit(),
            place: NamedReference::to(place, object),
        }
    }

    /// Toglie il riferimento: il commit è già anche fra i branch del remoto. Con lui se ne vanno quelli rimasti da
    /// un'altra volta.
    pub async fn forget_place(
        self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
    ) -> Result<(), GitError> {
        let known = KnownReferences::read(git.reader(), repository, &["refs/talea/"]).await?;
        let now = seconds_since_epoch();
        let is_old = |name: &str| {
            let begun = name.strip_prefix(PLACES)?.split_once('-')?.0.parse().ok()?;
            Some(now.saturating_sub(begun) > LASTING.as_secs())
        };
        // Uno che è solo il nome di un altro non l'ha creato Talea: eliminandolo sparirebbe quello.
        let old = known.all().filter(|(name, _)| is_old(name) == Some(true));
        let old = old.map(|(name, object)| NamedReference::to(name.to_owned(), object));
        for place in old.chain([self.place]) {
            let nothing = NamedReference::missing(place.name.clone());
            nothing.restore(git, repository, &place).await?;
        }
        Ok(())
    }
}

/// Un nome che chi ha preparato il repository non può indovinare: un riferimento può essere solo il nome di un altro.
pub(super) fn new_place() -> Result<String, GitError> {
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|error| GitError::Start(std::io::Error::other(error)))?;
    let (now, random) = (seconds_since_epoch(), u128::from_ne_bytes(random));
    Ok(format!("{PLACES}{now}-{random:032x}"))
}

fn seconds_since_epoch() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs())
}
