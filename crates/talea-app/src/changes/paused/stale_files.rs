//! File rimasti indietro quando il sistema non lascia lavorare git.

use std::collections::BTreeSet;

use talea_core::{CommitId, Head, OperationError, WorkTreeStatus};
use talea_git::{read_incoming, read_status, remove_files, written_from};

use super::Suspended;
use crate::changes::ChangeTurn;
use crate::changes::half_written::put_back_written;
use crate::changes::local_work::{ChangedFiles, parse_all};

/// Rimedia a ciò che git lascia a metà se il sistema non gli fa sostituire un file, per esempio perché un
/// altro programma lo tiene aperto: file con il vecchio contenuto, che sembrano modificati, e file nuovi di
/// un commit non ancora applicato, che gli impedirebbero di riprovare.
pub async fn replace_stale_files(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    after: &WorkTreeStatus,
) -> Result<(), OperationError> {
    let known = ChangedFiles::of(before).all();
    let versions = [&before.head, &after.head].map(Head::commit);
    let incoming = read_incoming(turn.git().reader(), turn.layout()).await;
    replace(turn, after, &known, versions, incoming).await
}

/// Lo stesso, se git non è riuscito ad abbandonare un'operazione: prima di fermarsi può aver già tolto ciò che questa
/// aveva portato, e concludendola mancherebbe.
pub async fn replace_abandoned_files(
    turn: &ChangeTurn,
    suspended: &Suspended,
) -> Result<(), OperationError> {
    let Suspended { status, start, .. } = suspended;
    let after = read_status(turn.git().reader(), turn.layout()).await?;
    let changed = status.unstaged.iter().map(|file| file.path.as_str());
    let known = changed.chain(ChangedFiles::of(status).new).collect();
    let start = start.as_ref().and_then(Head::commit);
    replace(turn, &after, &known, [status.head.commit(), start], start).await
}

/// Riporta alla versione in stage i file che contengono una di quelle indicate, o che mancano, e toglie quelli nuovi
/// che `incoming` stava portando. Restano com'erano i file con delle modifiche già note.
async fn replace(
    turn: &ChangeTurn,
    now: &WorkTreeStatus,
    known: &BTreeSet<&str>,
    versions: [Option<CommitId>; 2],
    incoming: Option<CommitId>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let is_unknown = |name: &&str| !known.contains(name);
    let stale = now.unstaged.iter().map(|file| file.path.as_str());
    let versions = versions.into_iter().flatten();
    let versions: Vec<_> = versions.map(|version| version.to_string()).collect();
    put_back_written(turn, parse_all(stale.filter(is_unknown))?, &versions).await?;
    if let Some(commit) = incoming {
        let new = parse_all(ChangedFiles::of(now).new.into_iter().filter(is_unknown))?;
        let written = written_from(git, layout, &commit.to_string(), new).await?;
        remove_files(layout, &written)?;
    }
    Ok(())
}
