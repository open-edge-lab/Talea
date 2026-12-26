//! Le mosse di cui è fatto un ritorno indietro.

use std::collections::BTreeSet;
use std::path::PathBuf;

use talea_core::{ChosenFiles, CommitId, ErrorCode, Head, OperationError, ReferenceName};
use talea_git::{
    Arrival, BranchSettings, Destination, NamedReference, Purpose, Rewrite, SavedFiles, SavedStage,
    StagePicture, StagedFile, add_work_tree, delete_branch, drop_stash, list_stashes, move_head,
    picture_stage, read_head, read_status, remove_work_tree, rename_branch, restore_branch,
    restore_stage, store_stash, switch,
};

use crate::changes::{ChangeTurn, changed_files, clear_local_changes};

/// Ciò che riporta indietro una parte del repository. Ogni variante conosce lo stato lasciato dalla
/// modifica, e parte solo se è ancora quello.
#[derive(Debug, Clone)]
pub enum Inverse {
    /// Riporta il branch corrente a un commit precedente, senza toccare stage e file.
    MoveHead {
        from: Head,
        to: Option<CommitId>,
    },
    /// Torna dove si era, sullo stesso branch o su un altro. Le modifiche locali restano, e se sono
    /// d'intralcio non cambia nulla.
    GoBack {
        from: Head,
        to: Head,
    },
    /// Toglie le modifiche locali, che un altro passo rimetterà com'erano. Parte solo se riguardano
    /// soltanto questi file.
    ClearLocalChanges {
        files: ChosenFiles,
    },
    /// Riscrive dei file di lavoro.
    RestoreFiles {
        files: ChosenFiles,
        before: SavedFiles,
        after: SavedFiles,
    },
    /// Rimette lo stage com'era.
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
    /// Toglie dall'elenco uno stash le cui modifiche sono tornate al loro posto.
    DropStash {
        stash: CommitId,
    },
    /// Rimette nell'elenco uno stash che ne era stato tolto.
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
    /// File che riscrive, se li conosce già.
    pub fn files(&self) -> Option<&ChosenFiles> {
        match self {
            Self::RestoreFiles { files, .. } | Self::ClearLocalChanges { files } => Some(files),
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
            Self::ClearLocalChanges { files } => {
                let status = read_status(git.reader(), layout).await?;
                let known: BTreeSet<_> = files.names().collect();
                changed_files(&status).is_subset(&known)
            }
            Self::RestoreFiles {
                files,
                before,
                after,
            } => {
                let now = SavedFiles::read(git, layout, files, Purpose::Recognise).await?;
                now.is_between(before, after)
            }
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
            Self::DropStash { stash } => list_stashes(git.reader(), layout).await?.contains(stash),
            Self::StoreStash { stash, .. } => {
                !list_stashes(git.reader(), layout).await?.contains(stash)
            }
            Self::RemoveWorkTree { folder } => folder.is_dir(),
            Self::AddWorkTree { folder, .. } => !folder.exists(),
        })
    }

    pub async fn apply(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        match self {
            Self::MoveHead { from, to } => move_head(git, layout, from, *to).await?,
            Self::GoBack { from, to } => go_back(turn, from, to).await?,
            Self::ClearLocalChanges { files } => clear_local_changes(turn, files).await?,
            Self::RestoreFiles { before, .. } => before.restore(git, layout).await?,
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
            Self::DropStash { stash } => drop_stash(git, layout, *stash).await?,
            Self::StoreStash { stash, message } => {
                store_stash(git, layout, *stash, message).await?;
            }
            Self::RemoveWorkTree { folder } => remove_work_tree(git, layout, folder).await?,
            Self::AddWorkTree { folder, head } => {
                let name = named(head)?;
                let destination = destination(head, name.as_ref())?;
                add_work_tree(git, layout, folder, destination).await?;
            }
        }
        Ok(())
    }
}

async fn go_back(turn: &ChangeTurn, from: &Head, to: &Head) -> Result<(), OperationError> {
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
    let is_blocked = |detail: &str| OperationError::new(ErrorCode::UndoBlocked, detail);
    match switch(turn.git(), turn.layout(), destination).await? {
        Rewrite::Done => Ok(()),
        Rewrite::Blocked { files } => Err(is_blocked(&format!(
            "local changes are in the way: {}",
            files.join(", ")
        ))),
        _ => Err(is_blocked("git did not go back")),
    }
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
