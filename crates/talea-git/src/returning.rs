//! Appunto fra i dati di git: quale stash l'utente sta riprendendo, scegliendo fra le sue modifiche e quelle arrivate.
//!
//! Lo si scrive quando le modifiche sono già tutte nella cartella. Finché c'è, il ritorno è un'operazione in pausa come
//! le altre: si ritrova anche se Talea viene chiusa.

use std::io::Write;
use std::path::PathBuf;

use talea_core::{CommitId, RepositoryLayout};
use tempfile::NamedTempFile;
use tokio::io::AsyncReadExt;

use crate::error::GitError;
use crate::runner::Git;
use crate::stash::list_stashes;

const NAME: &str = "talea-returning-work";
/// Al posto di un commit, se manca.
const NOWHERE: &str = "-";
/// Più di così non lo ha scritto Talea: tre commit e il nome di un branch.
const LONGEST_BYTES: u64 = 4096;

/// Modifiche che stanno tornando.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturningStash {
    pub stash: CommitId,
    /// Da dove l'operazione ha preso il branch, e dove l'ha portato. Manca se non si può tornare indietro: intanto
    /// qualcun altro può aver creato un commit.
    pub moved: Option<[CommitId; 2]>,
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
    let mut parts = text.trim_end().splitn(4, ' ');
    let stash = CommitId::parse(parts.next()?)?;
    let moved = match (parts.next()?, parts.next()?) {
        (NOWHERE, NOWHERE) => None,
        (from, to) => Some([CommitId::parse(from)?, CommitId::parse(to)?]),
    };
    let branch = parts.next()?.to_owned();
    Some(ReturningStash {
        stash,
        moved,
        branch,
    })
}

pub fn write_returning(
    repository: &RepositoryLayout,
    returning: &ReturningStash,
) -> Result<(), GitError> {
    let ReturningStash {
        stash,
        moved,
        branch,
    } = returning;
    let moved = match moved {
        Some([from, to]) => format!("{from} {to}"),
        None => format!("{NOWHERE} {NOWHERE}"),
    };
    let place = place(repository);
    #[cfg(feature = "faults")]
    crate::faults::before_writing().map_err(|error| GitError::file(&place, error))?;
    let written = NamedTempFile::new_in(repository.git_dir()).and_then(|mut file| {
        writeln!(file, "{stash} {moved} {branch}")?;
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
        let [stash, from, to] = ["a1", "b2", "c3"].map(|part| part.repeat(20));
        let known = parse(&format!("{stash} {from} {to} feature/x\n")).unwrap();
        assert_eq!(known.stash.to_string(), stash);
        let moved = known.moved.unwrap().map(|commit| commit.to_string());
        assert_eq!(moved, [&*from, &*to]);
        assert_eq!(known.branch, "feature/x");
        let known = parse(&format!("{stash} - - main\n")).unwrap();
        assert_eq!(known.moved, None);
        let half = format!("{stash} {from} - main");
        for other in [
            "",
            "a b c d",
            &stash,
            &format!("{stash} {from} {to}"),
            &half,
        ] {
            assert_eq!(parse(other), None);
        }
    }
}
