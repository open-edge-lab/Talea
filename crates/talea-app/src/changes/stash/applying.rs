//! Uno stash che torna nella cartella, o che ci si trova già.

use std::collections::BTreeSet;

use talea_core::{
    ChangeKind, ChosenFiles, CommitId, ErrorCode, OperationError, RepositoryPath, WorkTreeStatus,
};
use talea_git::{
    Clearing, KnownContents, Rewrite, Stamps, apply_stash, checked_out_from, clear_files,
    is_work_file, known_contents, read_commit, read_merge_bases, read_registered, read_status,
    read_touched, registered_names, staged_as_in, stash_files, write_from_stash, written_from,
};

use crate::changes::ChangeTurn;
use crate::changes::local_work::{
    ChangedFiles, LocalWork, Scope, announced_files, choose, parse_all,
};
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
}

/// Applica uno stash alla cartella di lavoro com'è adesso, cioè come dice `status`, anche se ha altre
/// modifiche.
pub async fn apply_on_top(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
) -> Result<Applied, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let incoming = stash_files(git.reader(), layout, stash).await?;
    let changed = ChangedFiles::of(status).all();
    let files = incoming.iter().map(String::as_str);
    let both: BTreeSet<_> = files
        .clone()
        .filter(|name| changed.contains(name))
        .collect();
    let before = match choose(files.chain(changed))? {
        Some(files) => Some(LocalWork::keep(turn, files, Scope::FilesAndStage(status)).await?),
        None => None,
    };
    make_way_for(turn, status, stash, both).await?;
    let mut lacks_only_new = false;
    let (mut outcome, mut is_whole) = match apply_stash(git, layout, stash).await {
        Ok(reapplied) => {
            lacks_only_new = reapplied.lacks_only_new;
            (Ok(reapplied.rewrite), reapplied.is_whole)
        }
        Err(error) => (Err(OperationError::from(error)), true),
    };
    if let Ok(Rewrite::Unsure { reason }) = outcome {
        outcome = Err(OperationError::new(ErrorCode::FileNotWritable, reason));
    }
    let mut after = read_status(git.reader(), layout).await?;
    if outcome == Ok(Rewrite::Done)
        && let Some(lost) = lost_among(&after, &incoming, stash, turn).await?
    {
        write_from_stash(git, layout, stash, &lost).await?;
        after = read_status(git.reader(), layout).await?;
        is_whole &= lost_among(&after, &incoming, stash, turn).await?.is_none();
    }
    if matches!(outcome, Ok(Rewrite::Done | Rewrite::Conflicts))
        && let Some(work) = turn.repository().exact_copies().of(stash)
    {
        // Filtri e fine riga possono aver cambiato i byte: dove non si è unito nulla tornano quelli di prima.
        work.put_exact_back(turn, &versions_in(stash)).await;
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

/// Vero se nella cartella ci sono già tutte le modifiche di uno stash, identiche. Nel dubbio è falso.
pub async fn is_in_the_folder(turn: &ChangeTurn, stash: CommitId) -> Result<bool, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let names = stash_files(git.reader(), layout, stash).await?;
    let base = read_commit(git.reader(), layout, stash).await?.parents;
    let changed = read_touched(git.reader(), layout, base.first().copied(), stash).await?;
    let names = names.iter().map(String::as_str);
    let (removed, written): (Vec<_>, Vec<_>) =
        names.partition(|name| changed.removed.contains(*name));
    let mut files = parse_all(written)?;
    for commit in versions_in(stash) {
        let known = checked_out_from(git, layout, &commit, files.clone()).await;
        let known = known.unwrap_or_default();
        files.retain(|path| !known.contains(path));
    }
    let removed = parse_all(removed)?;
    Ok(files.is_empty() && !removed.iter().any(|path| is_work_file(layout, path)))
}

/// Commit con i contenuti di uno stash. Il secondo c'è solo se fra le modifiche ci sono dei file nuovi.
fn versions_in(stash: CommitId) -> [String; 2] {
    [stash.to_string(), format!("{stash}^3")]
}

/// Toglie dalla cartella i file che contengono già ciò che lo stash rimetterà: git si rifiuterebbe di
/// scriverci sopra. Succede se Talea si è chiusa mentre metteva da parte delle modifiche.
async fn make_way_for(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
    files: BTreeSet<&str>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let mut files = parse_all(files)?;
    let seen = Stamps::of(layout, &files);
    // In stage può esserci una versione che nello stash manca: allora decide l'utente. Se invece non ce n'è nessuna,
    // Talea si è chiusa dopo averlo già ripulito.
    let staged = staged_as_in(git.reader(), layout, &format!("{stash}^2"), &files).await?;
    let announced = announced_files(&status.unstaged);
    let changed: BTreeSet<_> = status.staged.iter().map(|it| it.path.as_str()).collect();
    files.retain(|path| {
        let is_free = !changed.contains(path.as_str()) || announced.contains(path.as_str());
        is_free || staged.contains(path)
    });
    let mut same = Vec::new();
    for commit in versions_in(stash) {
        if files.is_empty() {
            break;
        }
        let known = written_from(git, layout, &commit, files.clone()).await;
        let known = known.unwrap_or_default();
        files.retain(|path| !known.contains(path));
        same.extend(known);
    }
    let same = written_again(turn, status, stash, same).await?;
    match ChosenFiles::try_from(same) {
        Ok(same) => Ok(clear_files(git, layout, &same, &seen, Clearing::AllOrNone).await?),
        Err(_) => Ok(()),
    }
}

/// Fra i file che contengono già ciò che c'è nello stash, quelli che git riscriverà senza perdere nulla. Lo stash può
/// partire da un commit che poi l'utente ha annullato: le righe di quel commit sono solo nella cartella, e git
/// rimetterebbe soltanto le altre.
async fn written_again(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
    mut files: Vec<RepositoryPath>,
) -> Result<Vec<RepositoryPath>, OperationError> {
    if files.is_empty() {
        return Ok(files);
    }
    let (git, layout) = (turn.git().reader(), turn.layout());
    let base = read_commit(git, layout, stash).await?.parents;
    let (Some(base), Some(head)) = (base.first().copied(), status.head.commit()) else {
        return Ok(Vec::new());
    };
    // Da lì il branch è solo andato avanti: ciò che manca lo ha tolto un commit di dopo.
    if base == head || read_merge_bases(git, layout, base).await? == [base] {
        return Ok(files);
    }
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    let base = base.to_string();
    let (before, now) = tokio::try_join!(
        read_registered(git, layout, &base, &names),
        read_registered(git, layout, "HEAD", &names),
    )?;
    files.retain(|path| before.get(path.as_str()) == now.get(path.as_str()));
    Ok(files)
}

/// Completa ciò che Talea stava facendo se si è chiusa mentre metteva da parte delle modifiche: i file che aveva già
/// spostato tornano come nell'ultimo commit. Se no sembrerebbero eliminati dall'utente, e un commit li toglierebbe a
/// tutti. Ciò che contenevano è nello stash.
pub async fn replace_taken_away(turn: &ChangeTurn, stash: CommitId) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let status = read_status(git.reader(), layout).await?;
    let known = stash_files(git.reader(), layout, stash).await?;
    let Some(taken) = lost_among(&status, &known, stash, turn).await? else {
        return Ok(());
    };
    // Uno che compare adesso lo ha scritto l'utente.
    let seen = Stamps::of(layout, taken.iter());
    Ok(clear_files(git, layout, &taken, &seen, Clearing::WhatIsPossible).await?)
}

/// File che lo stash doveva rimettere, e che git ha invece tolto. Nessuno, quasi sempre.
async fn lost_among(
    after: &WorkTreeStatus,
    incoming: &BTreeSet<String>,
    stash: CommitId,
    turn: &ChangeTurn,
) -> Result<Option<ChosenFiles>, OperationError> {
    let deleted = after.unstaged.iter();
    let deleted = deleted.filter(|file| file.change == ChangeKind::Deleted);
    let deleted = deleted.map(|file| file.path.as_str());
    let deleted: Vec<_> = deleted.filter(|name| incoming.contains(*name)).collect();
    if deleted.is_empty() {
        return Ok(None);
    }
    // Fra le modifiche può esserci proprio la sua eliminazione.
    let kept = registered_names(turn.git().reader(), turn.layout(), stash, &deleted).await?;
    choose(kept.iter().map(String::as_str))
}

impl Applied {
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
