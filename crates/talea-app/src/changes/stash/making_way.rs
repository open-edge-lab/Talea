//! Il posto per uno stash che torna. Git non scrive dove un file c'è già, nemmeno se contiene proprio ciò che lui
//! rimetterebbe: Talea lo toglie prima, e dopo controlla che sia tornato identico.
//!
//! Prevederlo non basta. Lo stash può partire da un commit che poi l'utente ha annullato, il file può avere preso un
//! altro nome, un programma può unirlo a modo suo: in tutti i casi git risponde che è andata bene.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{
    Arrival, Clearing, Stamps, clear_files, find_overwritten, is_missing, is_work_file,
    read_filtered, read_registered, registered_names, same_as_staged, same_as_staged_in_any_case,
    staged_as_in, written_from,
};

use super::applying::versions_in;
use crate::changes::ChangeTurn;
use crate::changes::local_work::{LocalWork, announced_files, parse_all};

/// Nomi di uno stash dove adesso c'è qualcosa che git non conosce e che lo stato non elenca: di solito perché è
/// ignorato. `before` è la copia di com'era lo stage.
pub async fn find_unlisted(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    incoming: &BTreeSet<String>,
    before: &LocalWork,
) -> Result<BTreeSet<String>, OperationError> {
    let layout = turn.layout();
    let listed: BTreeSet<_> = status.untracked.iter().map(String::as_str).collect();
    let is_unknown = |name: &str| {
        RepositoryPath::parse(name).is_some_and(|path| {
            let is_staged = before.stage().is_some_and(|stage| stage.contains(&path));
            !is_staged && !is_missing(layout, &path)
        })
    };
    let names = incoming.iter();
    let names = names.filter(|name| !listed.contains(name.as_str()) && is_unknown(name));
    let mut names: BTreeSet<_> = names.cloned().collect();
    // Quasi mai ce n'è. Dove il sistema non distingue le maiuscole può essere un file che lo stage conosce con un altro
    // nome: se contiene proprio quella versione non c'è nulla da difendere.
    let files = parse_all(names.iter().map(String::as_str))?;
    for known in same_as_staged_in_any_case(turn.git(), layout, files).await? {
        names.remove(known.as_str());
    }
    Ok(names)
}

/// Fra quelli trovati da [`find_unlisted`], quelli in cui git scriverebbe sopra a ciò che c'è senza dirlo.
pub async fn find_covered(
    turn: &ChangeTurn,
    stash: CommitId,
    unlisted: &BTreeSet<String>,
    cleared: &Cleared,
) -> Result<Vec<String>, OperationError> {
    // Quasi sempre.
    if unlisted.is_empty() {
        return Ok(Vec::new());
    }
    let (git, layout) = (turn.git().reader(), turn.layout());
    let mut files = parse_all(unlisted.iter().map(String::as_str))?;
    files.retain(|path| is_work_file(layout, path));
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    // Al posto di un file può esserci una cartella di file ignorati, o il contrario.
    let arrivals = [Arrival::Change {
        from: format!("{stash}^1"),
        to: stash.to_string(),
    }];
    let written = async {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        registered_names(git, layout, stash, &names).await
    };
    let elsewhere = find_overwritten(git, layout, &arrivals);
    let (written, elsewhere) = tokio::try_join!(written, elsewhere)?;
    let is_cleared = |name: &str| cleared.present.iter().any(|path| path.as_str() == name);
    let found = written.into_iter().chain(elsewhere);
    let found = found.filter(|name| unlisted.contains(name) && !is_cleared(name));
    Ok(found.collect::<BTreeSet<_>>().into_iter().collect())
}

/// File dello stash modificati solo in ciò che un filtro non registra, come i risultati di un notebook. Lo stato li dà
/// per modificati, ma riprendendo uno stash che aveva qualcosa in stage git ci scrive sopra senza dirlo.
pub async fn find_unregistered(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    incoming: &BTreeSet<String>,
    cleared: &Cleared,
) -> Result<Vec<String>, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    // Di uno solo annunciato in stage non c'è ancora nulla.
    let announced = announced_files(&status.unstaged);
    let modified = status.unstaged.iter().map(|it| it.path.as_str());
    let modified = modified.filter(|name| incoming.contains(*name) && !announced.contains(name));
    let mut files = parse_all(modified)?;
    files.retain(|path| !cleared.present.contains(path) && !cleared.removed.contains(path));
    // Se cambiano solo i fine riga non si perde nulla.
    let filtered = read_filtered(git.reader(), layout, &files).await?;
    files.retain(|path| filtered.contains(path.as_str()));
    let same = same_as_staged(git, layout, files).await?;
    Ok(same.iter().map(ToString::to_string).collect())
}

/// File tolti dalla cartella per fare posto a uno stash.
#[derive(Debug, Default)]
pub struct Cleared {
    /// Contenevano già ciò che lo stash rimetterà.
    present: BTreeSet<RepositoryPath>,
    /// Erano già eliminati, anche in stage, come li eliminerà lo stash: sono tornati com'erano nell'ultimo commit.
    removed: BTreeSet<RepositoryPath>,
}

/// Toglie dalla cartella ciò che lo stash rimetterà uguale. Succede se lo si era ripreso tenendone la copia, o se Talea
/// si è chiusa mentre metteva da parte delle modifiche. `seen` è di prima che se ne facesse una copia: se da allora un
/// file è stato salvato non cambia nulla.
pub async fn make_way_for(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
    files: BTreeSet<&str>,
    seen: Option<&Stamps>,
) -> Result<Cleared, OperationError> {
    let Some(seen) = seen else {
        return Ok(Cleared::default());
    };
    let (git, layout) = (turn.git(), turn.layout());
    let mut files = parse_all(files)?;
    // In stage può esserci una versione che nello stash manca: allora decide l'utente. Se invece non ce n'è nessuna,
    // Talea si è chiusa dopo averlo già ripulito.
    let staged = staged_as_in(git.reader(), layout, &format!("{stash}^2"), &files).await?;
    let announced = announced_files(&status.unstaged);
    let changed: BTreeSet<_> = status.staged.iter().map(|it| it.path.as_str()).collect();
    files.retain(|path| {
        let is_free = !changed.contains(path.as_str()) || announced.contains(path.as_str());
        is_free || staged.contains(path)
    });
    let (present, missing): (Vec<_>, Vec<_>) = files
        .into_iter()
        .partition(|path| is_work_file(layout, path));
    // Senza un commit git si rifiuta di riprendere ciò che non è nuovo, e i file possono restare dove sono.
    let is_unborn = status.head.commit().is_none();
    let versions = &versions_in(stash)[usize::from(is_unborn)..];
    let cleared = Cleared {
        present: written_as_in(turn, versions, present).await,
        removed: removed_by(turn, stash, &staged, missing).await?,
    };
    let all = cleared.present.iter().chain(&cleared.removed);
    match ChosenFiles::try_from(all.cloned().collect::<Vec<_>>()) {
        Ok(all) => clear_files(git, layout, &all, seen, Clearing::AllOrNone).await?,
        Err(_) => return Ok(Cleared::default()),
    }
    Ok(cleared)
}

/// Fra i file indicati, quelli che contengono proprio ciò che registra uno dei commit di uno stash.
async fn written_as_in(
    turn: &ChangeTurn,
    versions: &[String],
    mut files: Vec<RepositoryPath>,
) -> BTreeSet<RepositoryPath> {
    let mut same = BTreeSet::new();
    for commit in versions {
        // Uno stash ha un commit per i file nuovi solo se ce ne sono: se manca, non se ne sa nulla.
        let known = written_from(turn.git(), turn.layout(), commit, files.clone()).await;
        let known = known.unwrap_or_default();
        files.retain(|path| !known.contains(path));
        same.extend(known);
    }
    same
}

/// Fra i file che non ci sono, quelli che anche lo stage ha già eliminato e che lo stash eliminerà.
async fn removed_by(
    turn: &ChangeTurn,
    stash: CommitId,
    staged: &BTreeSet<RepositoryPath>,
    files: Vec<RepositoryPath>,
) -> Result<BTreeSet<RepositoryPath>, OperationError> {
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    if names.is_empty() {
        return Ok(BTreeSet::new());
    }
    let (git, layout) = (turn.git().reader(), turn.layout());
    let [tracked, new] = versions_in(stash);
    let mut kept = read_registered(git, layout, &tracked, &names).await?;
    // Uno stash ha un commit per i file nuovi solo se ce ne sono.
    kept.extend(
        read_registered(git, layout, &new, &names)
            .await
            .unwrap_or_default(),
    );
    let is_removed =
        |path: &RepositoryPath| staged.contains(path) && !kept.contains_key(path.as_str());
    Ok(files.into_iter().filter(is_removed).collect())
}

impl Cleared {
    /// I file che contenevano già ciò che lo stash ha rimesso.
    pub fn is_present(&self, path: &RepositoryPath) -> bool {
        self.present.contains(path)
    }

    /// File che non sono tornati proprio com'erano, anche se git ha risposto che è andata bene. In un conflitto le
    /// righe che mancano non si vedono: vale anche per quelli.
    pub async fn not_back(
        &self,
        turn: &ChangeTurn,
        stash: CommitId,
        after: &WorkTreeStatus,
    ) -> Vec<String> {
        if self.present.is_empty() && self.removed.is_empty() {
            return Vec::new();
        }
        let present = self.present.iter().cloned().collect();
        let back = written_as_in(turn, &versions_in(stash), present).await;
        let open: BTreeSet<_> = after.conflicted.iter().map(|it| it.path.as_str()).collect();
        let is_back = |path: &&RepositoryPath| {
            let is_same = if self.removed.contains(*path) {
                !is_work_file(turn.layout(), path)
            } else {
                back.contains(*path)
            };
            is_same && !open.contains(path.as_str())
        };
        let all = self.present.iter().chain(&self.removed);
        let gone = all.filter(|path| !is_back(path));
        gone.map(ToString::to_string).collect()
    }
}
