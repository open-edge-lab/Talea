//! Modifiche locali che impediscono un'unione. Git si rifiuterebbe comunque: saperlo prima permette di metterle da parte, o
//! di dire all'utente quali sono.

use std::collections::BTreeSet;

use talea_core::{
    ChangeKind, CommitId, OperationError, RepositoryLayout, RepositoryPath, WorkTreeStatus,
};
use talea_git::{
    Foresight, find_obstructed, is_repository, is_work_file, read_hidden, read_touched_by_merge,
    written_from,
};

use super::ChangeTurn;
use super::hidden::refuse_if_any;
use super::local_work::{announced_files, parse_all};

/// File che un'unione cambierà.
#[derive(Debug, Clone)]
pub struct MergeReach {
    names: BTreeSet<String>,
    /// Vero se, non riuscendo, git riscriverebbe anche tutti gli altri.
    is_everything: bool,
}

impl MergeReach {
    /// Se il risultato non si conosce ancora, quelli che potrebbe cambiare. `bases` sono i commit in comune.
    pub async fn read(
        turn: &ChangeTurn,
        commit: CommitId,
        bases: &[CommitId],
        foresight: &Foresight,
    ) -> Result<Self, OperationError> {
        let names = if let Some(foreseen) = foresight.known() {
            foreseen.names()
        } else {
            let (git, layout) = (turn.git().reader(), turn.layout());
            let touched = read_touched_by_merge(git, layout, bases, commit).await?;
            &touched.brought | &touched.removed
        };
        Ok(Self {
            names,
            is_everything: foresight.goes_back(),
        })
    }

    fn includes(&self, name: &str) -> bool {
        self.is_everything || self.names.contains(name)
    }

    /// Rifiuta l'unione se cambierebbe un file nascosto a git, e modificato: nemmeno Talea può metterlo da parte.
    pub async fn refuse_hidden(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let layout = turn.layout();
        let hidden = read_hidden(turn.git().reader(), layout).await?;
        let hidden = hidden.iter().map(String::as_str);
        let touched = parse_all(hidden.filter(|name| self.includes(name)))?;
        // Quasi sempre.
        if touched.is_empty() {
            return Ok(());
        }
        let (present, others): (Vec<_>, Vec<_>) = touched
            .into_iter()
            .partition(|path| is_work_file(layout, path));
        let same = written_from(turn.git(), layout, "HEAD", present.clone()).await?;
        let changed = present.iter().filter(|path| !same.contains(*path));
        // Al suo posto può esserci altro, come una cartella: per riscriverlo git la toglierebbe.
        let replaced = others
            .iter()
            .filter(|path| find_obstructed(layout, [*path]).is_some());
        refuse_if_any(changed.chain(replaced).map(RepositoryPath::as_str))
    }

    pub fn obstacles(&self, layout: &RepositoryLayout, status: &WorkTreeStatus) -> Vec<String> {
        // Con qualcosa in stage, o con un file solo annunciato, non si comincia mai: anche se l'unione non li riguarda.
        let mut found = BTreeSet::new();
        for file in &status.staged {
            if let ChangeKind::Renamed { from } = &file.change {
                found.insert(from.as_str());
            }
            found.insert(&file.path);
        }
        found.extend(announced_files(&status.unstaged));
        // Un submodule fermo su un altro commit non lo impedisce, e nemmeno uno che manca.
        let is_submodule = |file: &str| {
            let path = RepositoryPath::parse(file);
            path.is_some_and(|path| is_repository(layout.root(), &path))
        };
        for file in &status.unstaged {
            let is_unchanged = file.change == ChangeKind::Modified && is_submodule(&file.path);
            if self.includes(&file.path) && !is_unchanged {
                found.insert(&file.path);
            }
        }
        found.into_iter().map(str::to_owned).collect()
    }
}
