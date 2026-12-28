//! Quando le modifiche tornate dopo un pull sono al sicuro nei file, e il loro stash non serve più.

use talea_core::{ChosenFiles, CommitId, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{ChosenVersions, find_absent, has_conflict_markers, read_registered, stash_files};

use super::Returning;
use crate::changes::ChangeTurn;
use crate::changes::local_work::{ChangedFiles, parse_all};

/// Vero se nella cartella c'è ancora tutto ciò che è tornato. Ricominciando da capo dal terminale, con
/// `git reset --hard` o passando a un altro branch, le modifiche restano solo nello stash.
pub async fn is_all_there(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
    known: Option<&Returning>,
) -> Result<bool, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let names = stash_files(git.reader(), layout, stash).await?;
    let names = names.iter().map(String::as_str);
    let resolved = status.resolved.iter().map(|it| it.path.as_str());
    for path in parse_all(names.clone().chain(resolved))? {
        // Abbandonando il pull i conflitti si chiudono prima di togliere i loro segni: se Talea si è chiusa lì, sembrano
        // risolti.
        if has_conflict_markers(layout, &path)? {
            return Ok(false);
        }
    }
    // Se intanto un file ha preso un altro nome le modifiche sono tornate lì, e lo stash non lo dice.
    let elsewhere = known.and_then(|known| known.returned.also_changed.as_ref());
    let elsewhere = elsewhere.into_iter().flat_map(ChosenFiles::names);
    let mut elsewhere = without_traces(turn, status, elsewhere).await?;
    let mut gone = without_traces(turn, status, names).await?;
    if gone.is_empty() && elsewhere.is_empty() {
        return Ok(true);
    }
    if let Some(left) = known.and_then(|known| known.left.as_ref()) {
        // Un collega può aver fatto le stesse modifiche: allora non ce ne sono già da quando sono tornate.
        let moved = left.now(turn).await?.unlike(left, left);
        gone.retain(|path| moved.contains(path));
        elsewhere.retain(|path| moved.contains(path));
    }
    Ok(elsewhere.is_empty() && find_absent(git, layout, stash, gone).await?.is_empty())
}

/// Fra i file indicati, quelli in cui non si vede più nulla di ciò che è tornato: né una modifica, né una scelta.
async fn without_traces(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    names: impl Iterator<Item = &str>,
) -> Result<Vec<RepositoryPath>, OperationError> {
    let mut names: Vec<_> = names.collect();
    // Se i conflitti sono spariti senza che nessuno li risolvesse, l'utente ha ricominciato da capo: ciò che è cambiato
    // può averlo scritto dopo.
    if status.resolved.is_empty() {
        return parse_all(names);
    }
    let changed = ChangedFiles::of(status).all();
    names.retain(|name| !changed.contains(name));
    if !names.is_empty() {
        // Di un file si può aver scelto proprio la versione arrivata, e allora è quella registrata.
        let (git, layout) = (turn.git().reader(), turn.layout());
        let registered = read_registered(git, layout, "HEAD", &names).await?;
        let chosen = ChosenVersions::read(layout);
        names.retain(|name| !chosen.is_still(name, registered.get(*name)));
    }
    parse_all(names)
}
