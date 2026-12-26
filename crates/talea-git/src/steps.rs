//! Passi ancora da fare di un'operazione in pausa: un rebase, o una serie di commit da copiare.

use std::io;
use std::path::Path;

use talea_core::RepositoryLayout;

use crate::error::GitError;

pub const OF_REBASE: &str = "rebase-merge/git-rebase-todo";
pub const OF_SERIES: &str = "sequencer/todo";

/// Decine di migliaia di commit. Oltre non è più un elenco scritto da git.
const LONGEST_LIST_BYTES: u64 = 16 * 1024 * 1024;

/// Tutti gli elenchi presenti.
pub async fn read_steps(repository: &RepositoryLayout) -> Result<Vec<String>, GitError> {
    let mut lists = Vec::new();
    for name in [OF_REBASE, OF_SERIES] {
        lists.extend(read_list(repository.git_dir(), name).await?);
    }
    Ok(lists)
}

/// Un elenco, se c'è. Sempre per intero: chi ha preparato l'archivio può aver scritto un comando in fondo,
/// dopo migliaia di righe innocue.
pub async fn read_list(git_dir: &Path, name: &str) -> Result<Option<String>, GitError> {
    let place = git_dir.join(name);
    let read = async {
        let size = tokio::fs::metadata(&place).await?.len();
        if size > LONGEST_LIST_BYTES {
            return Err(io::Error::other("the list of steps is too long"));
        }
        tokio::fs::read(&place).await
    };
    match read.await {
        Ok(content) => Ok(Some(String::from_utf8_lossy(&content).into_owned())),
        Err(error) if is_missing(&error) => Ok(None),
        Err(error) => Err(GitError::file(&place, error)),
    }
}

fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

/// Commit nominati in un elenco, in qualunque passo.
pub fn commits_in(steps: &str) -> impl Iterator<Item = &str> {
    let words = steps
        .lines()
        .flat_map(|step| step.split_whitespace().skip(1).take(2));
    words.filter(|word| {
        (4..=64).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

#[cfg(test)]
mod tests {
    use super::{commits_in, read_list};

    #[test]
    fn commits_are_found_in_every_step() {
        let steps = "pick 1a2b3c4 Title\nmerge -C 5d6e7f8 topic # x\nexec cafe --now\n# 9999999\nlabel onto\n";
        let commits: Vec<_> = commits_in(steps).collect();
        // Una parola che somiglia a un commit costa solo una ricerca in più.
        assert_eq!(commits, ["1a2b3c4", "5d6e7f8", "cafe", "9999999"]);
    }

    #[tokio::test]
    async fn a_list_is_read_to_the_end() {
        let folder = tempfile::tempdir().unwrap();
        let padding = "# nothing to see here\n".repeat(20_000);
        std::fs::write(folder.path().join("todo"), format!("{padding}exec evil\n")).unwrap();
        let list = read_list(folder.path(), "todo").await.unwrap().unwrap();
        assert!(list.ends_with("exec evil\n"));
        assert_eq!(read_list(folder.path(), "missing").await.unwrap(), None);
    }
}
