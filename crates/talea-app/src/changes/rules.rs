//! File scritti con le regole di altri commit. Come git scrive un file, per esempio con quali fine riga, lo dice
//! `.gitattributes`; quando quello cambia però git riscrive solo i file di cui cambia il contenuto.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{
    Arrival, Clearing, Stamps, checked_out_from, clear_files, is_work_file, read_arriving,
    read_difference,
};

use super::ChangeTurn;
use super::local_work::{ChangedFiles, parse_all};

/// File che, tornando indietro, resterebbero scritti con le regole del commit che si lascia: il loro contenuto è lo
/// stesso. Sono quelli dei commit che un rebase ha riapplicato, e quelli che hanno lasciato il posto alle modifiche di
/// prima.
pub struct OtherRules {
    files: Vec<RepositoryPath>,
    /// Da prima di tornare indietro, quando erano proprio come li aveva scritti git. Dopo non si capisce più: per git
    /// possono sembrare modificati.
    seen: Stamps,
}

impl OtherRules {
    /// Da chiamare prima di tornare a un commit. Niente se le regole sono le stesse, come quasi sempre. `cleared` sono
    /// i file che hanno lasciato il posto.
    pub async fn read(
        turn: &ChangeTurn,
        status: &WorkTreeStatus,
        to: CommitId,
        cleared: Option<&ChosenFiles>,
    ) -> Result<Option<Self>, OperationError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        let Some(left) = status.head.commit() else {
            return Ok(None);
        };
        let changed = read_difference(git, layout, left, to).await?;
        if !changed.iter().any(|name| is_rule(name)) {
            return Ok(None);
        }
        let replayed = Arrival::Replay {
            onto: to.to_string(),
        };
        let replayed = read_arriving(git, layout, &[replayed]).await;
        let local = ChangedFiles::of(status).all();
        let names = replayed.iter().flatten().map(String::as_str);
        let names = names.chain(cleared.into_iter().flat_map(ChosenFiles::names));
        let names: BTreeSet<_> = names
            .filter(|name| !changed.contains(*name) && !local.contains(name))
            .collect();
        let files = parse_all(names)?;
        let seen = Stamps::of(layout, &files);
        Ok(Some(Self { files, seen }))
    }

    /// Da chiamare appena tornati: li riscrive con le regole di adesso.
    pub async fn leave(self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let Self { mut files, seen } = self;
        files.retain(|path| is_work_file(layout, path) && seen.is_current(layout, path));
        let right = checked_out_from(git, layout, "HEAD", files.clone()).await?;
        files.retain(|path| !right.contains(path));
        if let Ok(wrong) = ChosenFiles::try_from(files) {
            clear_files(git, layout, &wrong, &seen, Clearing::WhatIsPossible).await?;
        }
        Ok(())
    }
}

fn is_rule(name: &str) -> bool {
    name.rsplit('/').next() == Some(".gitattributes")
}
