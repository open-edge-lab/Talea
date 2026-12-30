//! Uno stash che torna nella cartella.

use std::collections::BTreeSet;

use talea_core::{
    ChosenFiles, CommitId, ErrorCode, OperationError, RepositoryPath, WorkTreeStatus,
};
use talea_git::{
    Clearing, GitError, KnownContents, Rewrite, Stamps, StashRules, apply_stash, clear_files,
    is_work_file, known_contents, read_status, registered_names, stash_files,
};

use super::completing::JustApplied;
use super::making_way::{find_covered, find_unlisted, find_unregistered, make_way_for};
use crate::changes::ChangeTurn;
use crate::changes::local_work::{ChangedFiles, LocalWork, Scope, choose};
use crate::changes::unregistered::keep_what_is_not_back;
use crate::changes::work_return::changed_since;

/// Com'è andato il ritorno di uno stash, e com'era la cartella prima.
#[derive(Debug)]
pub struct Applied {
    pub outcome: Result<Rewrite, OperationError>,
    /// Falso se non è tornato in stage ciò che di un file era diverso da quello sul disco.
    pub is_whole: bool,
    /// Manca se non c'era nulla da rimettere.
    pub before: Option<LocalWork>,
    /// File cambiati fuori da quelli dello stash: succede se nel frattempo hanno preso un altro nome.
    pub also_changed: Option<ChosenFiles>,
    /// Quando li si è guardati.
    seen: Stamps,
    /// Vero se manca solo qualche file nuovo, perché ne è arrivato un altro con lo stesso nome.
    pub lacks_only_new: bool,
    /// Ultimo commit dopo il ritorno: intanto l'utente può averne creato uno.
    pub head: Option<CommitId>,
}

/// Uno stash, e i file che riguarda.
#[derive(Debug)]
pub struct KnownStash {
    commit: CommitId,
    files: BTreeSet<String>,
}

impl KnownStash {
    pub async fn read(turn: &ChangeTurn, stash: CommitId) -> Result<Self, GitError> {
        Ok(Self {
            commit: stash,
            files: stash_files(turn.git().reader(), turn.layout(), stash).await?,
        })
    }
}

/// Applica uno stash alla cartella di lavoro com'è adesso, cioè come dice `status`, anche se ha altre
/// modifiche.
pub async fn apply_on_top(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: &KnownStash,
) -> Result<Applied, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let KnownStash {
        commit: stash,
        files: incoming,
    } = stash;
    let stash = *stash;
    let changed = ChangedFiles::of(status).all();
    let files = incoming.iter().map(String::as_str);
    let chosen = choose(files.clone().chain(changed.iter().copied()))?;
    let before = async {
        match chosen {
            Some(files) => LocalWork::keep(turn, files, Scope::FilesAndStage(status))
                .await
                .map(Some),
            None => Ok(None),
        }
    };
    let (before, rules) = tokio::join!(before, StashRules::read(git, layout, stash));
    let before = before?;
    let unlisted = match &before {
        Some(before) => find_unlisted(turn, status, incoming, before).await?,
        None => BTreeSet::new(),
    };
    let both = files.filter(|name| changed.contains(name));
    let both = both.chain(unlisted.iter().map(String::as_str)).collect();
    let made = async {
        let seen = before.as_ref().map(LocalWork::stamps);
        let cleared = make_way_for(turn, status, stash, both, seen).await?;
        let mut covered = find_covered(turn, stash, &unlisted, &cleared).await?;
        covered.extend(find_unregistered(turn, status, incoming, &cleared).await?);
        Ok::<_, OperationError>((cleared, covered))
    };
    let (cleared, covered) = match made.await {
        Ok(made) => made,
        Err(error) => {
            // Tornano lo stage e ciò che si era già tolto. Un file che c'è può averlo appena salvato l'utente.
            if let Some(before) = &before {
                if let Err(problem) = before.undo_clearing(turn, |_| true).await {
                    tracing::error!(%problem, "the way made for a stash could not be undone");
                }
                // Se la copia era vecchia non si è tolto nulla: ciò che l'utente ha salvato ha solo sostituito il suo.
                let is_taken = error.code != ErrorCode::FilesChanged;
                let nothing = BTreeSet::new();
                let taken = |_: &RepositoryPath| is_taken;
                return Err(keep_what_is_not_back(turn, before, taken, &nothing, error).await);
            }
            return Err(error);
        }
    };
    if !covered.is_empty() {
        return Ok(Applied::refused(turn, covered, before, status));
    }
    let (mut lacks_only_new, mut is_sparse) = (false, false);
    let applying = async {
        let rules = rules?;
        apply_stash(git, layout, &rules).await
    };
    let (mut outcome, is_whole) = match applying.await {
        Ok(reapplied) => {
            (lacks_only_new, is_sparse) = (reapplied.lacks_only_new, reapplied.is_sparse);
            (Ok(reapplied.rewrite), reapplied.is_whole)
        }
        Err(error) => (Err(OperationError::from(error)), true),
    };
    if let Ok(Rewrite::Unsure { reason }) = outcome {
        outcome = Err(OperationError::new(ErrorCode::FileNotWritable, reason));
    }
    let mut after = read_status(git.reader(), layout).await?;
    if lacks_only_new || matches!(outcome, Ok(Rewrite::Done | Rewrite::Conflicts)) {
        let applied = JustApplied {
            turn,
            stash,
            incoming,
            cleared: &cleared,
            before: before.as_ref(),
            is_sparse,
        };
        let refusal = match applied.complete(&mut after).await {
            Ok(files) if files.is_empty() => None,
            Ok(files) => Some(Ok(Rewrite::Blocked { files })),
            Err(error) => Some(Err(error)),
        };
        if let Some(refusal) = refusal {
            (outcome, lacks_only_new) = (refusal, false);
        }
    }
    let known = before.as_ref().map(LocalWork::files);
    let also_changed = changed_since(&after, status, known)?;
    let seen = also_changed.iter().flat_map(ChosenFiles::iter);
    Ok(Applied {
        outcome,
        is_whole,
        seen: Stamps::of(layout, seen),
        also_changed: written_by_git(turn, &after, stash, also_changed).await?,
        before,
        lacks_only_new,
        head: after.head.commit(),
    })
}

/// Fra i file cambiati mentre git rimetteva uno stash, quelli che può aver cambiato lui: se nel frattempo hanno preso
/// un altro nome le modifiche vanno lì. Quelli nuovi, e quelli con un contenuto che non conosce, sono dell'utente.
async fn written_by_git(
    turn: &ChangeTurn,
    after: &WorkTreeStatus,
    stash: CommitId,
    files: Option<ChosenFiles>,
) -> Result<Option<ChosenFiles>, OperationError> {
    let Some(files) = files else {
        return Ok(None);
    };
    let (git, layout) = (turn.git(), turn.layout());
    let new = ChangedFiles::of(after).new;
    let tracked = files.iter().filter(|path| !new.contains(path.as_str()));
    let (present, missing): (Vec<_>, Vec<_>) = tracked
        .cloned()
        .partition(|path| is_work_file(layout, path));
    let mut known = known_contents(git, layout, present).await?;
    let foreign = staged_meanwhile(turn, after, stash, &known).await?;
    known.retain(|path| !foreign.contains(path));
    Ok(ChosenFiles::try_from(known.into_iter().chain(missing).collect::<Vec<_>>()).ok())
}

/// Fra i file indicati, quelli che l'ultimo commit non ha e che non vengono dallo stash: li ha messi in stage l'utente
/// proprio adesso, e git li conosce solo per questo.
async fn staged_meanwhile(
    turn: &ChangeTurn,
    after: &WorkTreeStatus,
    stash: CommitId,
    files: &BTreeSet<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let Some(head) = after.head.commit().filter(|_| !files.is_empty()) else {
        return Ok(BTreeSet::new());
    };
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    let registered = registered_names(git.reader(), layout, head, &names).await?;
    let is_registered = |path: &&RepositoryPath| registered.iter().any(|it| it == path.as_str());
    let new = files.iter().filter(|path| !is_registered(path));
    let new: Vec<_> = new.cloned().collect();
    if new.is_empty() {
        return Ok(BTreeSet::new());
    }
    let known = stash_files(git.reader(), layout, stash).await?;
    // Dove un file e una cartella si contendono lo stesso posto, git dà al file un altro nome: `nome~di chi`.
    let renamed = new.iter();
    let renamed = renamed.filter_map(|path| Some(path.as_str().rsplit_once('~')?.0));
    let names: Vec<_> = known.iter().map(String::as_str).chain(renamed).collect();
    let mut versions: Vec<_> = versions_in(stash).into();
    versions.extend([format!("{stash}^2"), head.to_string()]);
    let contents = KnownContents::registered(git.reader(), layout, &versions, &names).await;
    let from_git = contents.among(git, layout, &new).await?;
    let foreign = new.into_iter().filter(|path| !from_git.contains(path));
    Ok(foreign.collect())
}

/// Commit con i contenuti di uno stash. Il secondo c'è solo se fra le modifiche ci sono dei file nuovi.
pub fn versions_in(stash: CommitId) -> [String; 2] {
    [stash.to_string(), format!("{stash}^3")]
}

impl Applied {
    /// Al posto di questi file c'è altro: git non ha ancora scritto nulla.
    fn refused(
        turn: &ChangeTurn,
        files: Vec<String>,
        before: Option<LocalWork>,
        status: &WorkTreeStatus,
    ) -> Self {
        Self {
            outcome: Ok(Rewrite::Blocked { files }),
            is_whole: false,
            before,
            also_changed: None,
            seen: Stamps::of(turn.layout(), []),
            lacks_only_new: false,
            head: status.head.commit(),
        }
    }

    /// Toglie ciò che git può aver scritto prima di fermarsi: tutto torna com'era.
    pub async fn take_away(self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let cleared = match &self.also_changed {
            Some(files) => {
                clear_files(git, layout, files, &self.seen, Clearing::WhatIsPossible).await
            }
            None => Ok(()),
        };
        // Uno che non si è potuto togliere non deve impedire agli altri di tornare.
        let back = match &self.before {
            Some(before) => before.put_back_over(turn).await,
            None => Ok(()),
        };
        back.and(cleared.map_err(Into::into))
    }
}
