//! Ciò che l'utente ha fatto durante una pausa, e che non riguarda l'operazione. Saltando un commit o
//! abbandonando tutto, git porterebbe via anche questo.

use std::collections::BTreeSet;

use talea_core::{
    ChangeKind, ChosenFiles, CommitId, OperationError, PausedOperation, RepositoryPath,
    WorkTreeStatus,
};
use talea_git::{
    LastMerged, StagedFiles, folded, is_work_file, moved_from, staged_as_in, unstage_files,
};

use super::step::Step;
use crate::changes::ChangeTurn;
use crate::changes::hidden::changed_hidden;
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
        let Some(head) = status.head.commit().filter(|_| !status.staged.is_empty()) else {
            return Ok(Self::default());
        };
        let staged = WorkTreeStatus {
            conflicted: Vec::new(),
            ..only_staged(status)
        };
        // Un conflitto risolto viene sempre dall'operazione, anche se il file ha cambiato nome.
        let resolved: BTreeSet<_> = status.resolved.iter().map(|it| it.path.as_str()).collect();
        let staged = ChangedFiles::of(&staged).tracked.into_iter();
        let staged = parse_all(staged.filter(|name| !resolved.contains(name)))?;
        let suspended = Suspension { paused, head };
        let brought = brought_among(turn, suspended, &staged).await?;
        let own = staged.into_iter().filter(|path| !brought.contains(path));
        let mut edited = parse_all(edited(status))?;
        if !matches!(paused, PausedOperation::Rebase { .. }) {
            // Un rebase riscrive tutto, e di questi si occupa chi lo abbandona.
            edited.extend(changed_hidden(turn).await?);
        }
        let edited = edited.into_iter().filter(|path| brought.contains(path));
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

/// Fra i file in stage, quelli che contengono proprio ciò che ci ha messo l'operazione. Nel dubbio non ci sono: resta
/// una modifica di troppo, invece di sparirne una dell'utente.
async fn brought_among(
    turn: &ChangeTurn,
    suspended: Suspension<'_>,
    staged: &[RepositoryPath],
) -> Result<BTreeSet<RepositoryPath>, OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let step = Step::read(turn, suspended.paused).await?;
    let touched = step.touched(turn).await?;
    let is_touched = |path: &&RepositoryPath| touched.contains(path.as_str());
    let named: Vec<_> = staged.iter().filter(is_touched).cloned().collect();
    let Some(applied) = step.applied() else {
        return step.left_among(turn, suspended.head, &named).await;
    };
    let applied = applied.to_string();
    let mut brought = staged_as_in(git, layout, &applied, &named).await?;
    let mut rest: Vec<_> = staged.to_vec();
    rest.retain(|path| !brought.contains(path));
    if rest.is_empty() {
        return Ok(brought);
    }
    // Restano quelli in cui si uniscono due versioni, o che hanno cambiato cartella. E quelli dell'utente.
    if let Some(remade) = step.remake(turn, suspended.head).await {
        brought.extend(staged_as_in(git, layout, &remade, &rest).await?);
        return Ok(brought);
    }
    if let LastMerged::Known(merged) = LastMerged::read(git, layout, suspended.paused).await {
        let others = rest.iter().filter(|path| !is_touched(path)).cloned();
        let moved = moved_from(turn.git(), layout, &applied, others.collect()).await?;
        // Dove è arrivata una cartella, il file che c'era prima ha preso un altro nome.
        let is_replaced = |path: &RepositoryPath| {
            let folder = format!("{path}/");
            let mut brought = touched.brought.iter();
            brought.any(|name| name.starts_with(&folder))
        };
        rest.retain(|path| is_touched(&path) || moved.contains_key(path) || is_replaced(path));
        brought.extend(staged_as_in(git, layout, &merged, &rest).await?);
    } else {
        // Non tutte le strategie lo dicono, e può essere il risultato di qualcos'altro.
        rest.retain(|path| is_touched(&path));
        brought.extend(step.left_among(turn, suspended.head, &rest).await?);
    }
    Ok(brought)
}

/// Un'operazione in pausa, e il commit su cui ci si trova.
#[derive(Clone, Copy)]
struct Suspension<'a> {
    paused: &'a PausedOperation,
    head: CommitId,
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
    let touched = Step::read(turn, paused).await?.touched(turn).await?;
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
