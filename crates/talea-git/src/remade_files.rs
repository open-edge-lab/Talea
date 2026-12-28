//! Ciò che un'operazione in pausa ha lasciato in alcuni file, rifatto un file alla volta.
//!
//! Le versioni meno recenti di git non sanno rifare da parte un'unione intera, e non sempre ricordano che cosa ne è
//! venuto fuori. Qui si guardano solo le versioni di ogni file: di uno che ha cambiato nome non si sa nulla.

mod patch;

use std::collections::{BTreeMap, BTreeSet};

use talea_core::{CommitId, RepositoryLayout, RepositoryPath};

use self::patch::read_versions;
use crate::error::GitError;
use crate::registered::{Registered, read_registered};
use crate::runner::Git;
use crate::staged_file::{SETTLED, read_entries};
use crate::version_merge::{Versions, merge_versions};

/// Che cosa è stato riportato sul commit corrente.
#[derive(Debug, Clone, Copy)]
pub enum Remade {
    /// Ciò che è cambiato fra due commit. Senza il primo sono tutte cose nuove.
    Change {
        from: Option<CommitId>,
        to: CommitId,
    },
    /// La patch che `git am` sta applicando.
    Patch,
}

type Files = BTreeMap<String, Registered>;

/// Fra i file indicati, quelli che lo stage contiene proprio come li ha lasciati l'operazione. `head` è il commit su
/// cui si è fermata. Mancano quelli di cui non lo si può dire.
pub async fn staged_as_remade(
    git: &Git,
    repository: &RepositoryLayout,
    head: CommitId,
    remade: Remade,
    files: &[RepositoryPath],
) -> Result<BTreeSet<RepositoryPath>, GitError> {
    if files.is_empty() {
        return Ok(BTreeSet::new());
    }
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    let head = head.to_string();
    let read = async |commit: CommitId| {
        let commit = commit.to_string();
        read_registered(git, repository, &commit, &names).await
    };
    let arriving = async {
        match remade {
            Remade::Change { from, to } => {
                let base = match from {
                    Some(from) => read(from).await?,
                    None => Files::new(),
                };
                Ok((base, read(to).await?))
            }
            Remade::Patch => read_versions(git, repository).await,
        }
    };
    let (ours, staged, (base, theirs)) = tokio::try_join!(
        read_registered(git, repository, &head, &names),
        read_entries(git, repository, "--stage", &names),
        arriving,
    )?;
    let mut found = BTreeSet::new();
    for path in files {
        let name = path.as_str();
        let versions = [&base, &ours, &theirs].map(|known| known.get(name));
        let entries = staged.get(name).map(Vec::as_slice).unwrap_or_default();
        let is_same = match (remake(git, repository, versions).await?, entries) {
            (Some(None), []) => true,
            (Some(Some(remade)), [entry]) => {
                entry.version == SETTLED && entry.registered() == remade
            }
            _ => false,
        };
        if is_same {
            found.insert(path.clone());
        }
    }
    Ok(found)
}

/// Ciò che resta di un file, o niente se non lo si può dire.
async fn remake(
    git: &Git,
    repository: &RepositoryLayout,
    [base, ours, theirs]: [Option<&Registered>; 3],
) -> Result<Option<Option<Registered>>, GitError> {
    if theirs == base || theirs == ours {
        return Ok(Some(ours.cloned()));
    }
    if ours == base {
        return Ok(Some(theirs.cloned()));
    }
    let (Some(base), Some(ours), Some(theirs)) = (base, ours, theirs) else {
        return Ok(None);
    };
    let versions = Versions { base, ours, theirs };
    let merged = merge_versions(git, repository, versions).await?;
    Ok(merged.map(Some))
}
