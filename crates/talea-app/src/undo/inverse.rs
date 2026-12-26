//! Le mosse di cui è fatto un ritorno indietro.

use std::path::{Path, PathBuf};

use talea_core::{CommitId, ErrorCode, Head, OperationError, ReferenceName};
use talea_git::{
    Arrival, BranchSettings, Destination, NamedReference, Rewrite, SavedStage, StagePicture,
    StagedFile, add_work_tree, delete_branch, drop_stash, is_stage_empty, list_stashes, move_head,
    picture_stage, read_head, read_unregistered, rename_branch, restore_branch, restore_stage,
    store_stash, switch,
};

use crate::changes::{ChangeTurn, WorkReturn, remove_folder};

/// Ciò che riporta indietro una parte del repository. Ogni variante conosce lo stato lasciato dalla
/// modifica, e parte solo se è ancora quello.
#[derive(Debug, Clone)]
pub enum Inverse {
    /// Riporta il branch corrente a un commit precedente, senza toccare stage e file.
    MoveHead {
        from: Head,
        to: Option<CommitId>,
        /// Vero se il commit aveva messo in stage tutto da sé: se da allora non ci è finito altro, lo stage
        /// torna vuoto.
        was_stage_empty: bool,
    },
    /// Torna dove si era, sullo stesso branch o su un altro. Le modifiche locali restano, e se sono
    /// d'intralcio non cambia nulla.
    GoBack {
        from: Head,
        to: Head,
    },
    /// Rimette le modifiche locali com'erano.
    RestoreWork(Box<WorkReturn>),
    /// Rimette tutto lo stage com'era.
    RestoreStage {
        before: SavedStage,
        after: StagePicture,
    },
    /// Rimette nello stage ciò che conteneva di un file solo, anche un conflitto.
    RestoreStagedFile {
        before: StagedFile,
        after: StagedFile,
    },
    /// Elimina un branch appena creato.
    DeleteBranch {
        name: ReferenceName,
        created: NamedReference,
    },
    RestoreBranch {
        name: ReferenceName,
        commit: CommitId,
        settings: BranchSettings,
    },
    RenameBranch {
        from: ReferenceName,
        to: ReferenceName,
    },
    /// Riporta un tag com'era: può essere stato creato o eliminato.
    SetReference {
        before: NamedReference,
        after: NamedReference,
    },
    /// Toglie dall'elenco uno stash le cui modifiche sono tornate al loro posto. Se non c'è già più va bene
    /// così.
    DropStash {
        stash: CommitId,
    },
    /// Rimette nell'elenco uno stash che ne era stato tolto, se qualcuno non lo ha già fatto.
    StoreStash {
        stash: CommitId,
        message: String,
    },
    RemoveWorkTree {
        folder: PathBuf,
    },
    AddWorkTree {
        folder: PathBuf,
        head: Head,
    },
}

impl Inverse {
    /// Vero se cambia solo un nome, senza toccare branch corrente, stage e file.
    pub fn is_about_a_name(&self) -> bool {
        matches!(self, Self::DeleteBranch { .. } | Self::SetReference { .. })
    }

    /// Modifiche locali che rimette com'erano.
    pub fn work(&self) -> Option<&WorkReturn> {
        match self {
            Self::RestoreWork(work) => Some(work),
            _ => None,
        }
    }

    /// File che porta da un altro commit.
    pub fn arrival(&self) -> Option<Arrival> {
        match self {
            Self::GoBack { to, .. } => to.commit().map(|commit| Arrival::Whole {
                commit: commit.to_string(),
            }),
            _ => None,
        }
    }

    pub async fn is_possible(&self, turn: &ChangeTurn) -> Result<bool, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let read = async |name| NamedReference::read(git.reader(), layout, name).await;
        Ok(match self {
            Self::MoveHead { from, .. } | Self::GoBack { from, .. } => {
                read_head(git.reader(), layout).await? == *from
            }
            Self::RestoreWork(work) => work.is_possible(turn).await?,
            Self::RestoreStage { after, .. } => picture_stage(git, layout).await? == *after,
            Self::RestoreStagedFile { before, after } => {
                let now = StagedFile::read(git.reader(), layout, before.path()).await?;
                now == *after || now == *before
            }
            Self::DeleteBranch { created, .. } => read(created.name.clone()).await? == *created,
            Self::RestoreBranch { name, .. } => !read(NamedReference::branch(name)).await?.exists(),
            Self::RenameBranch { from, to } => {
                read(NamedReference::branch(from)).await?.exists()
                    && !read(NamedReference::branch(to)).await?.exists()
            }
            Self::SetReference { after, .. } => read(after.name.clone()).await? == *after,
            Self::DropStash { .. } | Self::StoreStash { .. } => true,
            Self::RemoveWorkTree { folder } => folder.is_dir(),
            Self::AddWorkTree { folder, .. } => !folder.exists(),
        })
    }

    /// Riporta anche ciò che git ha detto, se ha riscritto dei file: può non bastare per sapere se è
    /// riuscito.
    pub async fn apply(&self, turn: &ChangeTurn) -> Result<Rewrite, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let has_stash = async |stash| {
            let stashes = list_stashes(git.reader(), layout).await?;
            Ok::<_, OperationError>(stashes.contains(stash))
        };
        match self {
            Self::MoveHead {
                from,
                to,
                was_stage_empty,
            } => {
                let is_clean = *was_stage_empty && is_stage_empty(git.reader(), layout).await;
                move_head(git, layout, from, *to).await?;
                if let Some(to) = to.filter(|_| is_clean) {
                    restore_stage(git, layout, SavedStage::of_commit(to)).await?;
                }
            }
            Self::GoBack { from, to } => return go_back(turn, from, to).await,
            Self::RestoreWork(work) => work.apply(turn).await?,
            Self::RestoreStage { before, .. } => restore_stage(git, layout, *before).await?,
            Self::RestoreStagedFile { before, .. } => before.restore(git, layout).await?,
            Self::DeleteBranch { name, .. } => delete_branch(git, layout, name).await?,
            Self::RestoreBranch {
                name,
                commit,
                settings,
            } => restore_branch(git, layout, name, *commit, settings).await?,
            Self::RenameBranch { from, to } => rename_branch(git, layout, from, to).await?,
            Self::SetReference { before, after } => before.restore(git, layout, after).await?,
            Self::DropStash { stash } => {
                if has_stash(stash).await? {
                    drop_stash(git, layout, *stash).await?;
                }
            }
            Self::StoreStash { stash, message } => {
                if !has_stash(stash).await? {
                    store_stash(git, layout, *stash, message).await?;
                }
            }
            Self::RemoveWorkTree { folder } => {
                refuse_losing_files(turn, folder).await?;
                remove_folder(turn, folder).await?;
            }
            Self::AddWorkTree { folder, head } => {
                let name = named(head)?;
                let destination = destination(head, name.as_ref())?;
                add_work_tree(git, layout, folder, destination).await?;
            }
        }
        Ok(Rewrite::Done)
    }
}

async fn go_back(turn: &ChangeTurn, from: &Head, to: &Head) -> Result<Rewrite, OperationError> {
    let name = named(to)?;
    let destination = match (from, to, &name) {
        (
            Head::Branch { name: current, .. },
            Head::Branch {
                name: known,
                commit,
            },
            Some(name),
        ) if current == known => Destination::Moved {
            name,
            commit: *commit,
        },
        _ => destination(to, name.as_ref())?,
    };
    if let Some(commit) = to.commit() {
        let commit = commit.to_string();
        turn.beware_of(&[Arrival::Whole { commit }]).await?;
    }
    let is_blocked = |detail: &str| OperationError::new(ErrorCode::UndoBlocked, detail);
    match switch(turn.git(), turn.layout(), destination).await? {
        done @ (Rewrite::Done | Rewrite::Unsure { .. }) => Ok(done),
        Rewrite::Blocked { files } => Err(is_blocked(&format!(
            "local changes are in the way: {}",
            files.join(", ")
        ))),
        _ => Err(is_blocked("git did not go back")),
    }
}

/// Chi elimina una cartella di proposito sa che cosa contiene, chi annulla no: i file che nessun commit
/// registra possono essere nati dopo.
async fn refuse_losing_files(turn: &ChangeTurn, folder: &Path) -> Result<(), OperationError> {
    if !folder.exists() {
        return Ok(());
    }
    let git = turn.git().reader().without_filters();
    let files = read_unregistered(&git, folder).await?;
    if files.is_empty() {
        return Ok(());
    }
    let detail = format!("these files would be lost: {}", files.join(", "));
    Err(OperationError::new(ErrorCode::UndoBlocked, detail))
}

fn named(head: &Head) -> Result<Option<ReferenceName>, OperationError> {
    match head {
        Head::Branch { name, .. } => ReferenceName::parse(name.as_str())
            .map(Some)
            .ok_or_else(|| not_possible("the branch has a name that git would not accept")),
        Head::Detached { .. } => Ok(None),
        Head::Unborn { .. } => Err(not_possible("there was no commit to go back to")),
    }
}

fn destination<'a>(
    head: &Head,
    name: Option<&'a ReferenceName>,
) -> Result<Destination<'a>, OperationError> {
    let commit = head.commit().map(Destination::Commit);
    name.map(Destination::Branch)
        .or(commit)
        .ok_or_else(|| not_possible("there was no commit to go back to"))
}

fn not_possible(detail: &str) -> OperationError {
    OperationError::new(ErrorCode::UndoNotPossible, detail)
}
