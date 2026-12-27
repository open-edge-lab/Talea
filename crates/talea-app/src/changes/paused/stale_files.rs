//! File rimasti indietro quando il sistema non lascia lavorare git.

use talea_core::{Head, OperationError, WorkTreeStatus};
use talea_git::{Arrival, read_incoming};

use crate::changes::ChangeTurn;
use crate::changes::half_written::{HalfWritten, LeftStage, put_back_written};
use crate::changes::local_work::{ChangedFiles, parse_all};

/// Rimedia a ciò che git lascia a metà se il sistema non gli fa sostituire un file, per esempio perché un altro
/// programma lo tiene aperto: file con il vecchio contenuto, che sembrano modificati, e quelli già scritti di un commit
/// che non è riuscito ad applicare, che gli impedirebbero di riprovare.
pub async fn replace_stale_files(
    turn: &ChangeTurn,
    before: &WorkTreeStatus,
    after: &WorkTreeStatus,
) -> Result<(), OperationError> {
    let known = ChangedFiles::of(before).all();
    let stale = after.unstaged.iter().map(|file| file.path.as_str());
    let stale = parse_all(stale.filter(|name| !known.contains(name)))?;
    let versions = [&before.head, &after.head].map(Head::commit);
    let versions = versions.into_iter().flatten();
    let versions: Vec<_> = versions.map(|commit| commit.to_string()).collect();
    put_back_written(turn, stale, &versions).await?;
    let Some(incoming) = read_incoming(turn.git().reader(), turn.layout()).await else {
        return Ok(());
    };
    let arrivals = [Arrival::Steps {
        commits: vec![incoming],
        are_plain: true,
    }];
    let half_written = HalfWritten {
        turn,
        before,
        failed: after,
        stage: LeftStage::Untouched,
        arrivals: &arrivals,
        merged: None,
        is_elsewhere: false,
    };
    half_written.put_files_back().await
}
