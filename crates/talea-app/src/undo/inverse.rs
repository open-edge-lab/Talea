//! Le mosse di cui è fatto un ritorno indietro.

use std::path::{Path, PathBuf};

use talea_core::{CommitId, ErrorCode, Head, OperationError, ReferenceName, RepositoryPath};
use talea_git::{
    Arrival, BranchSettings, NamedReference, Rewrite, SavedStage, StagePicture, StagedFile,
    add_work_tree, delete_branch, drop_stash, is_stage, is_stage_empty, list_stashes, move_head,
    picture_stage, read_head, read_unregistered, rename_branch, restore_branch, restore_stage,
    store_stash,
};

use super::heads::{branch_of, destination, go_back, named};
use super::remotes::RemoteInverse;
use crate::changes::{ChangeTurn, WorkReturn, is_linked, is_open_elsewhere, remove_folder};

/// Ciò che riporta indietro una parte del repository. Ogni variante conosce lo stato lasciato dalla
/// modifica, e parte solo se è ancora quello o se il ritorno è già avvenuto.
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
    Remote(RemoteInverse),
}

impl Inverse {
    /// Vero se cambia solo un nome, senza toccare branch corrente, stage e file.
    pub fn is_about_a_name(&self) -> bool {
        matches!(self, Self::DeleteBranch { .. } | Self::SetReference { .. })
    }

    /// Vero se va fatto solo dopo aver visto che i file sono davvero tornati: se no, ciò che toglie non lo rimetterebbe
    /// nessuno.
    pub fn is_final(&self) -> bool {
        matches!(self, Self::DropStash { .. }) || self.is_about_a_name()
    }

    /// Vero se riporta altrove il branch corrente, o il commit corrente di chi lavora senza branch.
    pub fn moves_branch(&self) -> bool {
        matches!(self, Self::GoBack { from, to } if branch_of(from) == branch_of(to))
    }

    /// Modifiche locali che rimette com'erano.
    pub fn work(&self) -> Option<&WorkReturn> {
        match self {
            Self::RestoreWork(work) => Some(work),
            _ => None,
        }
    }

    /// File di cui torna aperto, o risolto, il conflitto.
    pub fn conflict(&self) -> Option<&RepositoryPath> {
        match self {
            Self::RestoreStagedFile { before, .. } => Some(before.path()),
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

    /// `head` è dove ci si trova.
    pub async fn is_possible(
        &self,
        turn: &ChangeTurn,
        head: &Head,
    ) -> Result<bool, OperationError> {
        Ok(self.is_as_left(turn, head).await? || self.is_done(turn, Some(head)).await?)
    }

    /// Vero se è un branch che si era spostato insieme a quello corrente, e che poi l'utente ha spostato di nuovo o ha
    /// eliminato: resta dov'è.
    pub async fn is_overtaken(&self, turn: &ChangeTurn) -> Result<bool, OperationError> {
        let Self::SetReference { before, after } = self else {
            return Ok(false);
        };
        let (git, layout) = (turn.git().reader(), turn.layout());
        let now = NamedReference::read(git, layout, after.name.clone()).await?;
        Ok(now != *after && now != *before)
    }

    /// Vero se il repository è ancora come lo ha lasciato la modifica.
    async fn is_as_left(&self, turn: &ChangeTurn, head: &Head) -> Result<bool, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let read = async |name| NamedReference::read(git.reader(), layout, name).await;
        Ok(match self {
            Self::MoveHead { from, .. } | Self::GoBack { from, .. } => head == from,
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
            Self::SetReference { after, .. } => {
                read(after.name.clone()).await? == *after && !is_open_elsewhere(turn, after).await?
            }
            Self::DropStash { .. } | Self::StoreStash { .. } => true,
            // Se l'utente l'ha eliminata da sé, git va ancora avvisato.
            Self::RemoveWorkTree { folder } => folder.is_dir() || is_linked(turn, folder).await?,
            Self::AddWorkTree { folder, .. } => !folder.exists(),
            Self::Remote(remote) => remote.is_as_left(turn).await?,
        })
    }

    /// Vero se è già tornato indietro qualcun altro, per esempio l'utente dal terminale. Non resta nulla da fare, e
    /// il passo non deve impedire di annullare quelli prima. `head` serve solo a quelli che lo cambiano.
    async fn is_done(
        &self,
        turn: &ChangeTurn,
        head: Option<&Head>,
    ) -> Result<bool, OperationError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        let read = async |name| NamedReference::read(git, layout, name).await;
        Ok(match self {
            Self::MoveHead { from, to, .. } => {
                head.is_some_and(|now| now.commit() == *to && branch_of(now) == branch_of(from))
            }
            Self::GoBack { to, .. } => head == Some(to),
            Self::DeleteBranch { created, .. } => !read(created.name.clone()).await?.exists(),
            Self::RestoreBranch { name, commit, .. } => {
                read(NamedReference::branch(name)).await?.commit() == Some(*commit)
            }
            Self::RenameBranch { from, to } => {
                !read(NamedReference::branch(from)).await?.exists()
                    && read(NamedReference::branch(to)).await?.exists()
            }
            Self::SetReference { before, .. } => read(before.name.clone()).await? == *before,
            Self::RemoveWorkTree { folder } => !folder.exists() && !is_linked(turn, folder).await?,
            Self::AddWorkTree { folder, .. } => folder.exists() && is_linked(turn, folder).await?,
            Self::RestoreStage { before, .. } => is_stage(git, layout, *before).await,
            Self::Remote(remote) => remote.is_done(turn).await?,
            Self::RestoreWork(_)
            | Self::RestoreStagedFile { .. }
            | Self::DropStash { .. }
            | Self::StoreStash { .. } => false,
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
        let head = match self {
            Self::MoveHead { .. } | Self::GoBack { .. } => {
                Some(read_head(git.reader(), layout).await?)
            }
            _ => None,
        };
        if self.is_done(turn, head.as_ref()).await? {
            return Ok(Rewrite::Done);
        }
        match self {
            Self::MoveHead { from, .. } | Self::GoBack { from, .. }
                if head.as_ref() != Some(from) =>
            {
                let detail = format!("the current commit was {from:?} and now is {head:?}");
                return Err(OperationError::new(ErrorCode::UndoNotPossible, detail));
            }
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
            Self::Remote(remote) => remote.apply(turn).await?,
        }
        Ok(Rewrite::Done)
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
