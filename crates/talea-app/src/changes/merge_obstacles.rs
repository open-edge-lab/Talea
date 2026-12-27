//! Modifiche locali che impediscono un'unione.
//!
//! Vanno trovate prima di provare. Quando non riesce, dalla versione 2.38 `git merge` torna indietro con `reset --hard`
//! e riprende le modifiche da uno stash: ciò che lo stash non contiene sparisce. Sono i file nascosti a git, e quelli
//! in una cartella che ha preso il posto di un file.

use std::collections::BTreeSet;

use talea_core::{
    ChangeKind, CommitId, OperationError, RepositoryLayout, RepositoryPath, WorkTreeStatus,
};
use talea_git::{
    Arrival, Rewrite, Touched, find_obstructed, is_repository, read_merge_base, read_touched,
    written_from,
};

use super::ChangeTurn;
use super::hidden::{read_present, refuse_if_any};
use super::local_work::{LocalWork, Scope, announced_files, choose};

/// Ciò che un'unione cambierà, e i file nascosti di cui tenere conto.
#[derive(Debug)]
pub struct MergeReach {
    touched: Touched,
    /// Quelli che sul disco non sono come nell'ultimo commit.
    hidden: Vec<RepositoryPath>,
}

impl MergeReach {
    /// Niente per le altre operazioni: se git le rifiuta non tocca nulla. Niente anche se il branch contiene già tutto:
    /// git risponde senza cominciare.
    pub async fn of(
        turn: &ChangeTurn,
        arrivals: &[Arrival],
    ) -> Result<Option<Self>, OperationError> {
        let merged = arrivals.iter().find_map(|arrival| match arrival {
            Arrival::Merge { commit } => Some(*commit),
            _ => None,
        });
        match merged {
            Some(commit) => Self::read(turn, commit).await,
            None => Ok(None),
        }
    }

    async fn read(turn: &ChangeTurn, commit: CommitId) -> Result<Option<Self>, OperationError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        let base = read_merge_base(git, layout, commit).await?;
        if base == Some(commit) {
            return Ok(None);
        }
        let touched = async {
            let touched = read_touched(git, layout, base, commit).await;
            touched.map_err(OperationError::from)
        };
        let hidden = async {
            let present = read_present(turn).await?;
            let same = written_from(turn.git(), layout, "HEAD", present.clone()).await?;
            let changed = present.into_iter().filter(|path| !same.contains(path));
            Ok(changed.collect())
        };
        let (touched, hidden) = tokio::try_join!(touched, hidden)?;
        Ok(Some(Self { touched, hidden }))
    }

    /// Rifiuta l'unione se cambierebbe un file nascosto a git, e modificato.
    pub fn refuse_hidden(&self) -> Result<(), OperationError> {
        let hidden = self.hidden.iter().map(RepositoryPath::as_str);
        refuse_if_any(hidden.filter(|name| self.touched.contains(name)))
    }

    /// Modifiche per cui git si rifiuterebbe, o che perderebbe tornando indietro.
    pub fn obstacles(&self, layout: &RepositoryLayout, status: &WorkTreeStatus) -> Vec<String> {
        // Con qualcosa in stage, o con un file solo annunciato, si rifiuta sempre: anche se l'unione non li riguarda.
        let mut found = BTreeSet::new();
        for file in &status.staged {
            if let ChangeKind::Renamed { from } = &file.change {
                found.insert(from.as_str());
            }
            found.insert(&file.path);
        }
        found.extend(announced_files(&status.unstaged));
        for file in &status.unstaged {
            let Some(path) = RepositoryPath::parse(file.path.as_str()) else {
                continue;
            };
            let is_deleted = file.change == ChangeKind::Deleted;
            let is_replaced = is_deleted && find_obstructed(layout, [&path]).is_some();
            // Un submodule fermo su un altro commit non lo impedisce.
            let is_submodule = !is_deleted && is_repository(layout.root(), &path);
            if is_replaced || (self.touched.contains(&file.path) && !is_submodule) {
                found.insert(&file.path);
            }
        }
        found.into_iter().map(str::to_owned).collect()
    }

    /// Esegue l'unione tenendo una copia delle modifiche che restano nella cartella. Se git si ferma a metà le riscrive:
    /// da uno stash possono tornare con fine riga diversi, o non tornare affatto.
    pub async fn protect(
        &self,
        turn: &ChangeTurn,
        status: &WorkTreeStatus,
        work: impl Future<Output = Result<Rewrite, OperationError>>,
    ) -> Result<Rewrite, OperationError> {
        let changed = status.unstaged.iter().map(|file| file.path.as_str());
        let hidden = self.hidden.iter().map(RepositoryPath::as_str);
        let copies = match choose(changed.chain(hidden).collect::<BTreeSet<_>>())? {
            Some(files) => Some(LocalWork::keep(turn, files, Scope::Files).await?),
            None => None,
        };
        let outcome = work.await;
        if matches!(outcome, Ok(Rewrite::Blocked { .. }) | Err(_))
            && let Some(copies) = &copies
        {
            copies.try_to_put_back(turn).await;
        }
        outcome
    }
}
