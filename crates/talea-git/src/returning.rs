//! Appunto fra i dati di git: quale stash l'utente sta riprendendo, scegliendo fra le sue modifiche e quelle arrivate.
//!
//! Lo si scrive quando le modifiche sono già tutte nella cartella. Finché c'è, il ritorno è un'operazione in pausa come le
//! altre: si ritrova anche se Talea viene chiusa.

use std::io::Write;
use std::path::PathBuf;

use talea_core::{CommitId, RepositoryLayout};
use tempfile::NamedTempFile;
use tokio::io::AsyncReadExt;

use crate::error::GitError;
use crate::runner::Git;
use crate::stash::list_stashes;

const NAME: &str = "talea-returning-work";
/// Più di così non lo ha scritto Talea: due commit e il nome di un branch.
const LONGEST_BYTES: u64 = 4096;

/// Modifiche che stanno tornando.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturningStash {
    pub stash: CommitId,
    /// Commit su cui sono tornate. Quello da cui venivano lo ricorda lo stash.
    pub onto: CommitId,
    /// Il branch corrente in quel momento.
    pub branch: String,
}

/// Niente se nel frattempo qualcuno ha eliminato lo stash: allora è finita lì.
pub async fn read_returning(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Option<ReturningStash>, GitError> {
    // Quasi sempre non c'è, e basta guardare un file.
    let Ok(file) = tokio::fs::File::open(place(repository)).await else {
        return Ok(None);
    };
    let mut text = String::new();
    let read = file.take(LONGEST_BYTES).read_to_string(&mut text).await;
    let Some(returning) = read.ok().and_then(|_| parse(&text)) else {
        return Ok(None);
    };
    let stashes = list_stashes(git, repository).await?;
    Ok(Some(returning).filter(|known| stashes.contains(&known.stash)))
}

/// Come lo scrive [`write_returning`].
fn parse(text: &str) -> Option<ReturningStash> {
    let mut parts = text.trim_end().splitn(3, ' ');
    Some(ReturningStash {
        stash: CommitId::parse(parts.next()?)?,
        onto: CommitId::parse(parts.next()?)?,
        branch: parts.next()?.to_owned(),
    })
}

pub fn write_returning(
    repository: &RepositoryLayout,
    returning: &ReturningStash,
) -> Result<(), GitError> {
    let ReturningStash {
        stash,
        onto,
        branch,
    } = returning;
    let place = place(repository);
    #[cfg(feature = "faults")]
    crate::faults::before_writing().map_err(|error| GitError::file(&place, error))?;
    let written = NamedTempFile::new_in(repository.git_dir()).and_then(|mut file| {
        writeln!(file, "{stash} {onto} {branch}")?;
        // Sostituisce il file, senza scriverci dentro: potrebbe essere un collegamento.
        file.persist(&place)?;
        Ok(())
    });
    written.map_err(|error| GitError::file(&place, error))
}

pub fn forget_returning(repository: &RepositoryLayout) {
    if let Err(error) = crate::work_file::remove(&place(repository)) {
        tracing::warn!(%error, "the note about the returning changes was not removed");
    }
}

fn place(repository: &RepositoryLayout) -> PathBuf {
    repository.git_dir().join(NAME)
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn only_what_talea_wrote_is_understood() {
        let [stash, onto] = ["a1", "b2"].map(|part| part.repeat(20));
        let known = parse(&format!("{stash} {onto} feature/x\n")).unwrap();
        assert_eq!(known.stash.to_string(), stash);
        assert_eq!(known.onto.to_string(), onto);
        assert_eq!(known.branch, "feature/x");
        for other in ["", "a b c", &stash, &format!("{stash} {onto}")] {
            assert_eq!(parse(other), None);
        }
    }
}
