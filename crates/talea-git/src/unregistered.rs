//! Ciò che un file contiene e git non registra: lo toglie un filtro, come `nbstripout` con i risultati di un notebook.
//! Se il file viene sostituito, git non lo può restituire.

use std::collections::BTreeSet;

use talea_core::{Program, RepositoryLayout, RepositoryPath};

use crate::arrivals::{Arrival, read_arriving};
use crate::checked_out::{checked_out, write_as_checked_out};
use crate::error::GitError;
use crate::filters::read_filtered_by;
use crate::hashing::{Purpose, hash_as_registered};
use crate::runner::Git;
use crate::settings::filter_name;
use crate::staged_file::read_entries;
use crate::work_file::{WorkFile, is_readable};

/// Git LFS mette il contenuto altrove, tutto intero: non toglie nulla.
const LOSSLESS: &str = "lfs";

/// Filtri che possono togliere qualcosa da ciò che git registra.
#[derive(Debug, Clone, Default)]
pub struct StrippingFilters(BTreeSet<String>);

impl StrippingFilters {
    pub fn among(programs: &[Program]) -> Self {
        let names = programs.iter();
        let names = names.filter_map(|program| filter_name(&program.origin));
        let names = names.filter(|name| *name != LOSSLESS);
        Self(names.map(str::to_owned).collect())
    }

    /// Quasi sempre.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Fra i file che un'operazione sostituirà, quelli che contengono qualcosa che git non saprebbe restituire.
    pub async fn stripped_by(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        arrivals: &[Arrival],
    ) -> Result<Vec<RepositoryPath>, GitError> {
        if self.is_empty() || arrivals.is_empty() {
            return Ok(Vec::new());
        }
        let arriving = read_arriving(git, repository, arrivals).await;
        let names = if let Some(names) = arriving {
            names
        } else {
            // Se non si sa quali, possono essere tutti.
            let known = read_entries(git, repository, "--stage", &[]).await?;
            known.into_keys().collect()
        };
        let files = names.into_iter().filter_map(RepositoryPath::parse);
        self.stripped_among(git, repository, files.collect()).await
    }

    /// Fra i file indicati, quelli che contengono qualcosa che git non saprebbe restituire.
    pub async fn stripped_among(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        mut files: Vec<RepositoryPath>,
    ) -> Result<Vec<RepositoryPath>, GitError> {
        let filters = self.0.iter().map(String::as_str).collect();
        files.retain(|path| {
            let found = WorkFile::find(repository.root(), path);
            matches!(found, WorkFile::File { .. }) && is_readable(repository, path)
        });
        let filtered = read_filtered_by(git, repository, &filters, &files).await?;
        files.retain(|path| filtered.contains(path.as_str()));
        if files.is_empty() {
            return Ok(files);
        }
        // Come li registrerebbe adesso, e che cosa scriverebbe partendo da lì.
        let names: Vec<_> = files.iter().map(ToString::to_string).collect();
        let objects = hash_as_registered(git, repository, &names, Purpose::Keep).await?;
        let registered: Vec<_> = files.into_iter().zip(objects).collect();
        let whole = checked_out(git, repository, registered.iter().cloned()).await?;
        let mut stripped = Vec::new();
        for (path, object) in registered {
            if whole.contains(&path) {
                continue;
            }
            let written = write_as_checked_out(git, repository, &path, &object).await;
            let content = tokio::fs::read(repository.root().join(path.as_str())).await;
            // Se non si riesce a saperlo, meglio una copia in più.
            let differs_only_in_line_endings = match (written, content) {
                (Ok(written), Ok(content)) => {
                    without_line_endings(&written) == without_line_endings(&content)
                }
                _ => false,
            };
            if !differs_only_in_line_endings {
                stripped.push(path);
            }
        }
        Ok(stripped)
    }
}

/// I fine riga li può cambiare anche git: non sono lavoro di nessuno.
fn without_line_endings(content: &[u8]) -> Vec<u8> {
    let mut plain = Vec::with_capacity(content.len());
    let mut rest = content.iter().peekable();
    while let Some(byte) = rest.next() {
        if *byte != b'\r' || rest.peek() != Some(&&b'\n') {
            plain.push(*byte);
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::without_line_endings;

    #[test]
    fn only_whole_line_endings_are_ignored() {
        assert_eq!(without_line_endings(b"a\r\nb\n\rc\r"), b"a\nb\n\rc\r");
        assert_eq!(without_line_endings(b""), b"");
    }
}
