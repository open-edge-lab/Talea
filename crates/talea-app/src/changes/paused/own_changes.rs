//! Ciò che l'utente ha fatto durante una pausa, e che non riguarda l'operazione. Saltando un commit o
//! abbandonando tutto, git porterebbe via anche questo.

use std::collections::BTreeSet;

use talea_core::{
    ChangeKind, ChosenFiles, CommitId, OperationError, PausedOperation, RepositoryPath,
    WorkTreeStatus,
};
use talea_git::{
    LastMerged, StagedFiles, Touched, folded, is_work_file, read_commit, read_current,
    read_merge_bases, read_patched, read_touched, read_touched_by_merge, staged_as_in,
    unstage_files,
};

use crate::changes::ChangeTurn;
use crate::changes::local_work::{ChangedFiles, parse_all};

/// Ciò che l'utente ha messo in stage o modificato durante una pausa, fra i file che hanno qualcosa in stage. Le
/// scelte sui conflitti non contano: a quelle rinuncia insieme all'operazione.
#[derive(Debug, Default)]
pub struct OwnChanges {
    /// File di cui ha messo in stage una versione sua.
    pub staged: Option<ChosenFiles>,
    /// File portati dall'operazione, e così ancora in stage, che poi ha modificato.
    pub edited: Option<ChosenFiles>,
}

impl OwnChanges {
    pub async fn read(
        turn: &ChangeTurn,
        paused: &PausedOperation,
        status: &WorkTreeStatus,
    ) -> Result<Self, OperationError> {
        // Senza commit non c'è nulla a cui tornare: ciò che è in stage è tutto dell'operazione.
        if status.staged.is_empty() || status.head.commit().is_none() {
            return Ok(Self::default());
        }
        let staged = WorkTreeStatus {
            conflicted: Vec::new(),
            ..only_staged(status)
        };
        // Un conflitto risolto viene sempre dall'operazione, anche se il file ha cambiato nome.
        let resolved: BTreeSet<_> = status.resolved.iter().map(|it| it.path.as_str()).collect();
        let staged = ChangedFiles::of(&staged).tracked.into_iter();
        let staged = parse_all(staged.filter(|name| !resolved.contains(name)))?;
        let brought = brought_among(turn, paused, &staged).await?;
        let own = staged.into_iter().filter(|path| !brought.contains(path));
        let edited = parse_all(edited(status))?.into_iter();
        let edited = edited.filter(|path| brought.contains(path));
        Ok(Self {
            staged: ChosenFiles::try_from(own.collect::<Vec<_>>()).ok(),
            edited: ChosenFiles::try_from(edited.collect::<Vec<_>>()).ok(),
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        let files = self.staged.iter().chain(&self.edited);
        files.flat_map(ChosenFiles::names)
    }
}

/// Fra i file in stage, quelli che contengono proprio ciò che ci ha messo l'operazione.
async fn brought_among(
    turn: &ChangeTurn,
    paused: &PausedOperation,
    staged: &[RepositoryPath],
) -> Result<BTreeSet<RepositoryPath>, OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let last = LastMerged::read(git, layout, paused).await;
    if let LastMerged::Known(merged) = &last
        && let Ok(merged) = staged_as_in(git, layout, merged, staged).await
    {
        return Ok(merged);
    }
    // Restano i nomi dei file che può aver cambiato.
    let (touched, applied) = touched_by(turn, paused).await?;
    let named = staged.iter().filter(|path| touched.contains(path.as_str()));
    let named: Vec<_> = named.cloned().collect();
    match applied {
        // Uno in cui si uniscono due versioni può contenere anche il lavoro che l'utente ha appena ripreso: resta con le
        // sue modifiche.
        Some(commit) if last == LastMerged::Rewritten => {
            Ok(staged_as_in(git, layout, &commit.to_string(), &named).await?)
        }
        _ => Ok(named.into_iter().collect()),
    }
}

/// Lo stato senza ciò che non è in stage: durante una pausa, di solito quello che ha portato l'operazione.
pub fn only_staged(status: &WorkTreeStatus) -> WorkTreeStatus {
    WorkTreeStatus {
        unstaged: Vec::new(),
        untracked: Vec::new(),
        ..status.clone()
    }
}

/// File con delle modifiche fuori dallo stage, e che ci sono ancora.
fn edited(status: &WorkTreeStatus) -> impl Iterator<Item = &str> {
    let changed = status.unstaged.iter();
    let changed = changed.filter(|file| file.change != ChangeKind::Deleted);
    changed.map(|file| file.path.as_str())
}

/// File portati da un'operazione che crea un commit solo, e che nel frattempo l'utente ha modificato o tolto
/// dallo stage. Concludendola così, il commit perderebbe proprio ciò che doveva portare.
pub async fn left_out_of_commit(
    turn: &ChangeTurn,
    paused: &PausedOperation,
    status: &WorkTreeStatus,
) -> Result<Vec<String>, OperationError> {
    if (status.unstaged.is_empty() && status.untracked.is_empty()) || status.head.commit().is_none()
    {
        return Ok(Vec::new());
    }
    if matches!(paused, PausedOperation::ApplyPatches { .. }) {
        // Quali file riguardi una patch lo si sa solo dai loro nomi: a rifiutarsi ci pensa git.
        return Ok(Vec::new());
    }
    let (touched, _) = touched_by(turn, paused).await?;
    // Di un file eliminato lo stage non sa più nulla: se ne esiste uno nuovo con quel nome è dell'utente.
    let changed = status.unstaged.iter().map(|file| &file.path);
    let changed = changed.filter(|name| touched.contains(name));
    let new = status.untracked.iter();
    let new = new.filter(|name| touched.brought.contains(*name));
    Ok(changed.chain(new).cloned().collect())
}

/// File che l'operazione ha eliminato e che nel frattempo qualcuno ha riscritto. Tornando indietro git li
/// sostituirebbe, e se sono ignorati lo farebbe in silenzio.
pub fn recreated(turn: &ChangeTurn, status: &WorkTreeStatus, own: &OwnChanges) -> Vec<String> {
    let own: BTreeSet<_> = own.names().collect();
    let staged = || status.staged.iter();
    // Dove il sistema non distingue le maiuscole, con il vecchio nome si trova anche il file che ne ha uno nuovo.
    let present = staged().filter(|file| file.change != ChangeKind::Deleted);
    let present = present.map(|file| &file.path);
    let conflicted = status.conflicted.iter().map(|file| &file.path);
    let present: BTreeSet<_> = present.chain(conflicted).map(|name| folded(name)).collect();
    let deleted = staged().filter_map(|file| match &file.change {
        ChangeKind::Deleted => Some(&file.path),
        ChangeKind::Renamed { from } => Some(from),
        _ => None,
    });
    let is_there = |name: &&String| {
        let path = RepositoryPath::parse(name.as_str());
        !own.contains(name.as_str())
            && !present.contains(&folded(name))
            && path.is_some_and(|path| is_work_file(turn.layout(), &path))
    };
    deleted.filter(is_there).cloned().collect()
}

/// File in stage e modificati anche dopo. Saltando il commit git si ferma lì davanti, senza dire quali sono.
pub fn changed_twice(status: &WorkTreeStatus) -> BTreeSet<String> {
    let staged: BTreeSet<_> = status.staged.iter().map(|file| &file.path).collect();
    let changed = status.unstaged.iter().map(|file| &file.path);
    let changed = changed.filter(|name| staged.contains(name));
    changed.cloned().collect()
}

/// File che l'operazione può aver cambiato nel punto in cui si è fermata, e il commit che li registra come arrivano.
/// Nessuno, se non stava applicando nulla: allora ciò che è in stage lo ha messo l'utente.
async fn touched_by(
    turn: &ChangeTurn,
    paused: &PausedOperation,
) -> Result<(Touched, Option<CommitId>), OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let commit = match paused {
        PausedOperation::Merge { commit, .. } => {
            let bases = read_merge_bases(git, layout, *commit).await?;
            let touched = read_touched_by_merge(git, layout, &bases, *commit).await?;
            return Ok((touched, Some(*commit)));
        }
        PausedOperation::ApplyPatches { .. } => {
            let touched = read_patched(git, layout).await;
            return Ok((touched.unwrap_or_default(), None));
        }
        PausedOperation::Revert { commit, .. } => {
            let Some(commit) = commit else {
                return Ok((Touched::default(), None));
            };
            // Le stesse modifiche, al contrario: ciò che aveva tolto torna.
            let details = read_commit(git, layout, *commit).await?;
            if let Some(parent) = details.parents.first() {
                let touched = read_touched(git, layout, Some(*commit), *parent).await?;
                return Ok((touched, Some(*parent)));
            }
            Some(*commit)
        }
        PausedOperation::CherryPick { .. } | PausedOperation::Rebase { .. } => {
            read_current(git, layout).await
        }
    };
    let Some(commit) = commit else {
        return Ok((Touched::default(), None));
    };
    let details = read_commit(git, layout, commit).await?;
    let parent = details.parents.first().copied();
    let touched = read_touched(git, layout, parent, commit).await?;
    Ok((touched, Some(commit)))
}

/// Toglie dallo stage le modifiche dell'utente, che così restano nella cartella. Restituisce com'erano, per
/// rimetterle in stage se poi l'operazione resta in pausa.
pub async fn take_out(
    turn: &ChangeTurn,
    files: Option<&ChosenFiles>,
) -> Result<StagedFiles, OperationError> {
    let Some(files) = files else {
        return Ok(StagedFiles::default());
    };
    let (git, layout) = (turn.git(), turn.layout());
    let staged = StagedFiles::read(git.reader(), layout, files).await?;
    unstage_files(git, layout, files).await?;
    Ok(staged)
}
