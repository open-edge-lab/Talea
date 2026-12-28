//! Un'unione calcolata prima di cominciarla, e poi applicata in un passo solo.
//!
//! Dalla versione 2.38, se non riesce, `git merge` torna indietro da sé: riscrive i file come nell'ultimo commit e
//! riprende le modifiche da uno stash. Ciò che uno stash non contiene sparisce: i file nascosti a git, un altro
//! repository al posto di un file, ciò che si salva nel frattempo. Basta che un programma tenga aperto un file.
//!
//! Qui il risultato lo calcola `git merge-tree`, che non tocca né stage né file. A `git merge` lo si consegna con una
//! strategia che lo scrive come farebbe `git switch`, e che non gli dice mai di tornare indietro. Commit, messaggio,
//! hook e firma restano i suoi.

mod answer;
mod program_folder;
mod strategy;

use std::collections::BTreeSet;
use std::path::PathBuf;

use talea_core::{AnyBranch, CommitId, Head, RepositoryLayout};

use self::answer::Merged;
use self::program_folder::find_program_folder;
pub(crate) use self::strategy::{Ending, STRATEGY, Strategy, has_moved, reason_only};
use crate::arrivals::Arrival;
use crate::comparison::compare;
use crate::error::GitError;
use crate::merge_options::chooses_strategy;
use crate::overwriting::find_overwritten;
use crate::runner::{ChangingGit, Git};
use crate::settings::read_settings;
use crate::version::GitVersion;

/// Prima versione che sa calcolare un'unione da parte. È anche la prima in cui `git merge` torna indietro da sé.
const FIRST_FORESEEING: GitVersion = GitVersion::new(2, 38, 0);

/// Prima versione a cui si può dire da quale commit sono partite le due parti.
const FIRST_WITH_BASE: GitVersion = GitVersion::new(2, 40, 0);

/// Chi calcola il risultato di un'unione.
#[derive(Debug, Clone)]
pub enum Foresight {
    Known(Box<ForeseenMerge>),
    /// Git, mentre la esegue.
    LeftToGit {
        /// Vero se l'utente ha scelto una strategia per il branch corrente: è quella che userà git.
        is_strategy_chosen: bool,
        /// Vero se, non riuscendo, git tornerebbe indietro da sé cancellando ciò che non conosce.
        goes_back: bool,
    },
}

impl Foresight {
    pub fn known(&self) -> Option<&ForeseenMerge> {
        match self {
            Self::Known(merge) => Some(merge),
            Self::LeftToGit { .. } => None,
        }
    }

    pub fn goes_back(&self) -> bool {
        matches!(self, Self::LeftToGit { goes_back, .. } if *goes_back)
    }
}

/// Un'unione già calcolata. Stage e file sono ancora quelli di prima.
#[derive(Debug, Clone)]
pub struct ForeseenMerge {
    /// Commit corrente con cui è stata calcolata: se intanto ce n'è un altro, il risultato non vale più.
    head: CommitId,
    merged: Merged,
    /// File che cambierà, oltre a quelli in conflitto.
    changed: BTreeSet<String>,
    /// Vero se la cartella contiene solo una parte dei file.
    is_sparse: bool,
    /// Dove mettere il programma che la scriverà.
    place: PathBuf,
}

/// Vero se questa versione di git sa calcolare un'unione senza cominciarla.
pub fn can_foresee(git: &Git) -> bool {
    git.version() >= FIRST_FORESEEING
}

/// Calcola l'unione di un commit in quello corrente, che è `head`. `branch` è il nome con cui l'utente conosce l'altro,
/// e che ritroverà nei file in conflitto.
pub async fn foresee_merge(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    head: &Head,
    branch: &AnyBranch,
    commit: CommitId,
) -> Result<Foresight, GitError> {
    let settings = read_settings(git.reader(), repository);
    let is_able = can_foresee(git.reader());
    let Some(current) = head.commit().filter(|_| is_able) else {
        return Ok(Foresight::LeftToGit {
            is_strategy_chosen: chooses_strategy(&settings.await?, head),
            goes_back: false,
        });
    };
    // Le cartelle rinominate si possono seguire: che cosa coprirebbero lo si vede dal risultato.
    git.follow_folders();
    let merged = merge_commits(git, repository, current, branch, commit);
    let (calculated, settings) = tokio::try_join!(merged, settings)?;
    let is_strategy_chosen = chooses_strategy(&settings, head);
    let place = find_program_folder(repository).filter(|_| !is_strategy_chosen);
    let Some(place) = place else {
        // Se seguirle, unendo da solo, git lo deve sapere da chi controlla che cosa coprirebbe.
        git.leave_folders();
        return Ok(Foresight::LeftToGit {
            is_strategy_chosen,
            goes_back: true,
        });
    };
    let sparse = settings
        .iter()
        .rfind(|setting| setting.key == "core.sparsecheckout");
    let Calculated { merged, changed } = calculated;
    Ok(Foresight::Known(Box::new(ForeseenMerge {
        head: current,
        merged,
        changed,
        is_sparse: sparse.is_some_and(|setting| setting.value != "false"),
        place,
    })))
}

/// Vero se unendo un commit a quello corrente, che è `head`, cambierebbe qualcosa. Niente se questa versione di git non
/// lo sa dire prima.
pub async fn would_change(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    head: CommitId,
    commit: CommitId,
) -> Result<Option<bool>, GitError> {
    if !can_foresee(git.reader()) {
        return Ok(None);
    }
    let (ours, theirs) = (head.to_string(), commit.to_string());
    let merged = merge_apart(git, repository, None, &ours, &theirs).await?;
    let changed = read_changed(git, repository, &ours, &merged).await?;
    Ok(Some(!merged.is_clean || !changed.is_empty()))
}

/// Cartella con il risultato di un'operazione già cominciata, rifatto da parte: dice che cosa ci ha messo lei, qualunque
/// cosa sia successa dopo. Riporta sul commit corrente, che è `head`, ciò che è cambiato fra `from` e `to`; senza `from`
/// ci unisce `to`. Dove ci sono conflitti contiene i loro segni. Niente se questa versione di git non lo sa fare.
pub async fn remake(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    head: CommitId,
    from: Option<CommitId>,
    to: CommitId,
) -> Result<Option<String>, GitError> {
    let first = from.map_or(FIRST_FORESEEING, |_| FIRST_WITH_BASE);
    if git.reader().version() < first {
        return Ok(None);
    }
    let follows_folders = git.follows_folders();
    // Dal terminale le cartelle rinominate si seguono.
    git.follow_folders();
    let merged = merge_apart(git, repository, from, &head.to_string(), &to.to_string()).await;
    if !follows_folders {
        git.leave_folders();
    }
    Ok(Some(merged?.tree.to_string()))
}

struct Calculated {
    merged: Merged,
    /// File che cambierà, oltre a quelli in conflitto.
    changed: BTreeSet<String>,
}

async fn merge_commits(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    head: CommitId,
    branch: &AnyBranch,
    commit: CommitId,
) -> Result<Calculated, GitError> {
    let (ours, theirs) = (head.to_string(), commit.to_string());
    let mut merged = merge_apart(git, repository, None, &ours, &theirs).await?;
    if merged.follows_folders {
        let arrivals = [merged.arrival()];
        let covered = find_overwritten(git.reader(), repository, &arrivals).await?;
        if !covered.is_empty() {
            // Lì c'è un file che git non conosce. Quelli nuovi restano nella loro cartella.
            git.leave_folders();
            merged = merge_apart(git, repository, None, &ours, &theirs).await?;
        }
    }
    let changed = read_changed(git, repository, &ours, &merged).await?;
    let changed = &changed - &merged.conflicts.readable_names();
    if !merged.is_clean {
        merged = with_known_names(git, repository, branch, merged).await?;
    }
    Ok(Calculated { merged, changed })
}

/// Nomi dei file diversi fra un commit, o un risultato, e un altro risultato.
async fn read_changed(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    from: &str,
    to: &Merged,
) -> Result<BTreeSet<String>, GitError> {
    let comparison = compare(git.reader(), repository, from, &to.tree.to_string()).await?;
    Ok(comparison.into_all_names())
}

/// La stessa unione, con i nomi che l'utente conosce: nei file in conflitto, e a volte nel nome di un file, git scrive
/// i due commit così come glieli si indica.
///
/// Un nome può indicare altro: anche un tag si può chiamare come il branch, e il branch corrente può essersi mosso.
/// Vale solo se cambiano i segni, e nient'altro.
async fn with_known_names(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    branch: &AnyBranch,
    merged: Merged,
) -> Result<Merged, GitError> {
    for theirs in [branch.to_string(), branch.full_name()] {
        // Il nome può anche non indicare più nulla.
        let Ok(named) = merge_apart(git, repository, None, "HEAD", &theirs).await else {
            continue;
        };
        if !named.conflicts.are_between_same_versions(&merged.conflicts) {
            continue;
        }
        let changed = read_changed(git, repository, &merged.tree.to_string(), &named).await?;
        let conflicted = &named.conflicts.readable_names() | &merged.conflicts.readable_names();
        if changed.is_subset(&conflicted) {
            return Ok(named);
        }
    }
    Ok(merged)
}

/// Senza `base` l'antenato comune lo trova git.
async fn merge_apart(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    base: Option<CommitId>,
    ours: &str,
    theirs: &str,
) -> Result<Merged, GitError> {
    const COMMAND: &str = "merge-tree";
    let options = ["--write-tree", "-z", "--messages"].map(str::to_owned);
    let base = base.map(|base| format!("--merge-base={base}"));
    let arguments = options.into_iter().chain(base);
    let arguments = arguments.chain([ours, theirs].map(str::to_owned));
    let change = git.change(repository, COMMAND, arguments);
    let change = change.leaving_nested_alone().following_folders();
    let answer = change.answer().await?;
    let is_clean = match answer.exit_code {
        Some(0) => true,
        // C'è qualcosa da guardare.
        Some(1) => false,
        _ => return Err(answer.into_failure(COMMAND)),
    };
    Merged::parse(is_clean, &answer.stdout).ok_or_else(|| GitError::InvalidOutput {
        command: COMMAND,
        reason: format!(
            "unexpected answer {:?}",
            String::from_utf8_lossy(&answer.stdout)
        ),
    })
}

impl Merged {
    fn arrival(&self) -> Arrival {
        Arrival::Merged {
            tree: self.tree.to_string(),
            conflicted: self.conflicts.readable_names(),
        }
    }
}

impl ForeseenMerge {
    pub fn arrival(&self) -> Arrival {
        self.merged.arrival()
    }

    /// Commit a cui si unisce l'altro.
    pub(crate) fn start(&self) -> CommitId {
        self.head
    }

    /// Falso se prima del commit l'utente deve guardare qualcosa. Di solito dei file in conflitto, ma non sempre: git
    /// può non sapere in quale di due cartelle va un file nuovo.
    pub(crate) fn is_clean(&self) -> bool {
        self.merged.is_clean
    }

    /// File che l'unione cambierà, o di cui bisognerà scegliere una versione.
    pub fn names(&self) -> BTreeSet<String> {
        &self.changed | &self.merged.conflicts.readable_names()
    }
}
