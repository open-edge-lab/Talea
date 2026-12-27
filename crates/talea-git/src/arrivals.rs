//! File che un'operazione porterà nella cartella di lavoro.

use std::collections::BTreeSet;

use talea_core::{CommitId, RepositoryLayout};

use crate::comparison::{Comparison, compare, read_one_sided, read_replayed, read_written};
use crate::error::GitError;
use crate::programs::ProgramSources;
use crate::runner::{ChangingGit, Git, Reach};
use crate::stash::stash_files;

/// Da dove arrivano. I commit si possono indicare anche con il nome completo di un riferimento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arrival {
    /// Tutti quelli di un commit.
    Whole { commit: String },
    /// Quelli che un altro branch ha cambiato da quando si è separato da quello corrente. Come si uniranno lo si vedrà
    /// solo facendolo.
    Merge { commit: CommitId },
    /// Quelli di un'unione già calcolata.
    Merged {
        tree: String,
        /// Quelli di cui bisognerà scegliere una versione.
        conflicted: BTreeSet<String>,
    },
    /// Solo quelli cambiati fra due commit.
    Change { from: String, to: String },
    /// Quelli cambiati, uno alla volta, dai commit del branch corrente che si riapplicano su un altro. Per
    /// arrivarci si passa da lì: accanto c'è sempre un [`Self::Whole`].
    Replay { onto: String },
    /// Quelli cambiati, uno alla volta, dai commit che un'operazione in pausa deve ancora applicare.
    Steps {
        commits: Vec<CommitId>,
        /// Falso se fra i passi ce n'è uno che git affida a un altro comando.
        are_plain: bool,
    },
    /// Quelli di modifiche messe da parte.
    Stash { stash: CommitId },
    /// Questi, che tornano com'erano.
    Files { names: BTreeSet<String> },
    /// Non si riesce a sapere quali.
    Unknown,
}

impl Arrival {
    /// Commit da cui arrivano, se è uno solo. Di un'unione già calcolata è il risultato.
    pub fn commit(&self) -> Option<String> {
        match self {
            Self::Whole { commit } | Self::Change { to: commit, .. } => Some(commit.clone()),
            Self::Merge { commit } => Some(commit.to_string()),
            Self::Merged { tree, .. } => Some(tree.clone()),
            Self::Steps { commits, .. } => match commits.as_slice() {
                [commit] => Some(commit.to_string()),
                _ => None,
            },
            _ => None,
        }
    }

    /// Dipende da come lavora git, uguale dalla 2.37 alla 2.56: rimettendo a posto uno stash, per esempio,
    /// scrive i file nuovi con un altro comando.
    fn reach(&self, sources: &ProgramSources) -> Reach {
        let is_one_command = match self {
            Self::Whole { .. } | Self::Change { .. } | Self::Replay { .. } | Self::Files { .. } => {
                true
            }
            Self::Merge { .. } => !sources.are_merges_delegated,
            // I conflitti si registrano con un altro comando, quando i file ci sono già.
            Self::Merged { conflicted, .. } => conflicted.is_empty(),
            Self::Steps { are_plain, .. } => *are_plain,
            Self::Stash { .. } | Self::Unknown => false,
        };
        if is_one_command {
            Reach::OneCommand
        } else {
            Reach::ManyCommands
        }
    }
}

impl ChangingGit {
    /// Come [`Self::beware_of_files`], per tutto ciò che un'operazione porterà.
    pub async fn beware_of(
        &self,
        repository: &RepositoryLayout,
        arrivals: &[Arrival],
    ) -> Result<(), GitError> {
        let Some(sources) = self.sources() else {
            return Ok(());
        };
        let names = read_arriving(self.reader(), repository, arrivals).await;
        let affected = match &names {
            Some(names) => sources.affected_by(names.iter().map(String::as_str)),
            None => sources.affected_by_anything(),
        };
        let mut reaches = arrivals.iter().map(|arrival| arrival.reach(&sources));
        let reach = if names.is_some() && reaches.all(|reach| reach == Reach::OneCommand) {
            Reach::OneCommand
        } else {
            Reach::ManyCommands
        };
        self.beware_of_changes(affected, reach)
    }
}

/// Nomi di tutti i file che possono cambiare. Niente se non si riesce a saperlo.
pub async fn read_arriving(
    git: &Git,
    repository: &RepositoryLayout,
    arrivals: &[Arrival],
) -> Option<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for arrival in arrivals {
        match names_of(git, repository, arrival).await {
            Ok(found) => names.extend(found?),
            Err(error) => {
                tracing::warn!(%error, ?arrival, "the arriving files are unknown");
                return None;
            }
        }
    }
    Some(names)
}

/// Nomi che possono cambiare, compresi quelli di una cartella rinominata, dove git porta i cambiamenti fatti a
/// quella di prima. Niente se non si sanno.
async fn names_of(
    git: &Git,
    repository: &RepositoryLayout,
    arrival: &Arrival,
) -> Result<Option<BTreeSet<String>>, GitError> {
    let from_here = async |to: &str| compare(git, repository, "HEAD", to).await;
    let names = match arrival {
        Arrival::Whole { commit } => from_here(commit).await?.into_names(),
        Arrival::Merge { commit } => from_here(&commit.to_string()).await?.into_names(),
        Arrival::Merged { tree, conflicted } => {
            let mut names = from_here(tree).await?.into_names();
            names.extend(conflicted.iter().cloned());
            names
        }
        Arrival::Change { from, to } => {
            let mut names = compare(git, repository, from, to).await?.into_names();
            let Comparison { added, removed, .. } = from_here(to).await?;
            names.extend(added.into_iter().chain(removed));
            names
        }
        Arrival::Replay { onto } => read_replayed(git, repository, onto).await?,
        Arrival::Steps { commits, .. } => {
            let mut names = read_written(git, repository, commits).await?;
            names.extend(read_one_sided(git, repository, commits).await?);
            names
        }
        Arrival::Stash { stash } => {
            let mut names = stash_files(git, repository, *stash).await?;
            let Comparison { added, removed, .. } = from_here(&stash.to_string()).await?;
            // Un file che qui manca può avere un altro nome, e git ce lo riporta.
            if !names.is_disjoint(&added) {
                names.extend(removed);
            }
            names
        }
        Arrival::Files { names } => names.clone(),
        Arrival::Unknown => return Ok(None),
    };
    Ok(Some(names))
}
