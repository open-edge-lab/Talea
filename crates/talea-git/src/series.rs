//! Serie di commit da copiare, o da togliere, uno dopo l'altro. Le comincia solo il terminale, ma se si
//! fermano si possono continuare anche da qui.

use std::io::Write;
use std::path::PathBuf;

use talea_core::RepositoryLayout;
use tempfile::NamedTempFile;

use crate::error::GitError;
use crate::head::read_head;
use crate::paused::read;
use crate::replay::Pick;
use crate::runner::Git;
use crate::steps::{OF_SERIES, read_list};

/// Commit di una serie non ancora conclusi, compreso quello su cui si è fermata.
#[derive(Debug)]
pub struct Series {
    kind: Pick,
    lines: Vec<String>,
}

impl Series {
    pub async fn read(repository: &RepositoryLayout) -> Result<Option<Self>, GitError> {
        let todo = read_list(repository.git_dir(), OF_SERIES).await?;
        Ok(todo.as_deref().and_then(Self::parse))
    }

    fn parse(todo: &str) -> Option<Self> {
        let lines = todo.lines().map(str::trim);
        let lines = lines.filter(|line| !line.is_empty() && !line.starts_with('#'));
        let lines: Vec<_> = lines.map(str::to_owned).collect();
        let kind = match lines.first()?.split_whitespace().next()? {
            "pick" | "p" => Pick::Copy,
            "revert" => Pick::Opposite,
            _ => return None,
        };
        Some(Self { kind, lines })
    }

    pub fn kind(&self) -> Pick {
        self.kind
    }

    /// Commit dopo il primo dell'elenco.
    pub fn remaining(&self) -> u32 {
        u32::try_from(self.lines.len() - 1).unwrap_or(u32::MAX)
    }

    /// Fa in modo che `--continue` non lasci indietro un commit.
    ///
    /// Se un file nuovo impedisce di applicarne uno, git si ferma prima di cominciarlo. Poi però lo dà per
    /// concluso: `--continue` salta sempre il primo dell'elenco. Scriverlo due volte lo recupera.
    pub async fn keep_first(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
    ) -> Result<(), GitError> {
        // Qui git ricorda dove aveva lasciato il branch: se è ancora lì, il primo non è mai cominciato.
        let known = read(repository.git_dir(), "sequencer/abort-safety").await;
        let head = read_head(git, repository).await?.commit();
        let is_untouched = known
            .is_some_and(|known| head.is_some_and(|head| known.trim_end() == head.to_string()));
        if !is_untouched && !self.starts_with_a_merge(git, repository).await {
            return Ok(());
        }
        let mut todo = String::new();
        for line in self.lines.first().into_iter().chain(&self.lines) {
            todo.push_str(line);
            todo.push('\n');
        }
        let place = repository.git_dir().join(OF_SERIES);
        write_whole(&place, &todo).map_err(|error| GitError::file(&place, error))
    }

    /// Vero se il primo è un'unione che git non sa copiare, perché chi ha cominciato non ha detto rispetto a
    /// quale genitore: non può averlo già concluso.
    async fn starts_with_a_merge(&self, git: &Git, repository: &RepositoryLayout) -> bool {
        let options = read(repository.git_dir(), "sequencer/opts").await;
        if options.is_some_and(|options| options.contains("mainline")) {
            return false;
        }
        let commit = self
            .lines
            .first()
            .and_then(|line| line.split_whitespace().nth(1));
        let Some(commit) = commit else {
            return false;
        };
        let second = format!("{commit}^2");
        let reading = git.reading(repository, "rev-parse", ["--verify", "--quiet", &second]);
        reading.output().await.is_ok()
    }
}

/// Sostituisce un file tutto in una volta: chi lo legge trova il vecchio o il nuovo.
fn write_whole(place: &PathBuf, content: &str) -> std::io::Result<()> {
    let folder = place.parent().unwrap_or(place);
    let mut file = NamedTempFile::new_in(folder)?;
    file.write_all(content.as_bytes())?;
    file.persist(place)?;
    Ok(())
}
