//! Passi ancora da fare di un'operazione in pausa: un rebase, o una serie di commit da copiare.

use std::io::{self, Write};
use std::path::Path;

use talea_core::{CommitId, PausedOperation, RepositoryLayout};
use tempfile::NamedTempFile;

use crate::arrivals::Arrival;
use crate::error::GitError;
use crate::paused::read_autostashes;
use crate::runner::Git;

pub const OF_REBASE: &str = "rebase-merge/git-rebase-todo";
pub const OF_SERIES: &str = "sequencer/todo";

/// Decine di migliaia di commit. Oltre non è più un elenco scritto da git.
const LONGEST_LIST_BYTES: u64 = 16 * 1024 * 1024;

/// Git non scrive il nome di un commit con meno cifre.
const SHORTEST_NAME: usize = 4;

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

/// Vero se un rebase deve ancora cominciare il commit su cui si è fermato: di solito c'era un file nuovo d'intralcio, e
/// continuando ci riprova.
pub async fn is_to_be_retried(
    repository: &RepositoryLayout,
    commit: CommitId,
) -> Result<bool, GitError> {
    let list = read_list(repository.git_dir(), OF_REBASE).await?;
    let list = list.unwrap_or_default();
    let mut steps = list.lines().filter(|line| !line.trim().is_empty());
    let next = steps.next().unwrap_or_default().split_whitespace();
    let commit = commit.to_string();
    // Dopo il nome del passo possono esserci delle opzioni.
    let mut named = next.skip(1).take(2);
    Ok(named.any(|word| word.len() >= SHORTEST_NAME && commit.starts_with(word)))
}

/// Toglie dall'elenco il commit che un rebase riproverebbe: lo applicherebbe anche con `git rebase --skip`.
pub(crate) async fn leave_out_next(repository: &RepositoryLayout) -> Result<(), GitError> {
    let list = read_list(repository.git_dir(), OF_REBASE).await?;
    let mut list = without_first(&list.unwrap_or_default());
    list.push('\n');
    let place = repository.git_dir().join(OF_REBASE);
    write_whole(&place, &list).map_err(|error| GitError::file(&place, error))
}

/// Sostituisce un file tutto in una volta: chi lo legge trova il vecchio o il nuovo.
pub(crate) fn write_whole(place: &Path, content: &str) -> io::Result<()> {
    let folder = place.parent().unwrap_or(place);
    let mut file = NamedTempFile::new_in(folder)?;
    file.write_all(content.as_bytes())?;
    file.persist(place)?;
    Ok(())
}

fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

/// Ciò che porterà ancora nella cartella un'operazione in pausa, se la si continua. Niente se resta solo da
/// registrare ciò che c'è già.
pub async fn read_remaining(
    git: &Git,
    repository: &RepositoryLayout,
    paused: &PausedOperation,
) -> Vec<Arrival> {
    let mut arrivals = read_autostashes(git, repository).await;
    let list = match paused {
        PausedOperation::Merge { .. } | PausedOperation::WorkReturn { .. } => return arrivals,
        // Sono delle patch, non dei commit.
        PausedOperation::ApplyPatches { .. } => Ok(None),
        PausedOperation::Rebase { .. } => read_list(repository.git_dir(), OF_REBASE).await,
        PausedOperation::CherryPick { commit, .. } | PausedOperation::Revert { commit, .. } => {
            let list = read_list(repository.git_dir(), OF_SERIES).await;
            match list {
                Ok(None) => return arrivals,
                // Il primo è quello su cui si è fermata, a meno che non sia nemmeno cominciato.
                Ok(Some(list)) if commit.is_some() => Ok(Some(without_first(&list))),
                list => list,
            }
        }
    };
    let steps = match list {
        Ok(Some(list)) => steps_in(git, repository, &list).await,
        _ => None,
    };
    match steps {
        Some((commits, _)) if commits.is_empty() => {}
        Some((commits, are_plain)) => arrivals.push(Arrival::Steps { commits, are_plain }),
        None => arrivals.push(Arrival::Unknown),
    }
    arrivals
}

/// Commit che verranno applicati, e se lo farà git da sé. Niente se non si sa.
async fn steps_in(
    git: &Git,
    repository: &RepositoryLayout,
    list: &str,
) -> Option<(Vec<CommitId>, bool)> {
    let (names, are_plain) = commits_to_apply(list)?;
    Some((resolve(git, repository, &names).await.ok()?, are_plain))
}

fn without_first(list: &str) -> String {
    let is_step = |line: &&str| !line.trim().is_empty() && !line.starts_with('#');
    let steps: Vec<_> = list.lines().filter(is_step).skip(1).collect();
    steps.join("\n")
}

/// Commit che i passi applicheranno. Accanto, falso se per qualche passo git si serve di altri comandi. Niente
/// se fra i passi ce n'è uno che porta altrove, o che non si conosce.
fn commits_to_apply(list: &str) -> Option<(Vec<&str>, bool)> {
    let mut commits = Vec::new();
    let mut are_plain = true;
    for line in list.lines() {
        let mut words = line.split_whitespace();
        let Some(step) = words.next().filter(|step| !step.starts_with('#')) else {
            continue;
        };
        are_plain &= matches!(
            step,
            "pick" | "p" | "revert" | "drop" | "d" | "noop" | "break" | "b" | "update-ref" | "u"
        );
        match step {
            "pick" | "p" | "revert" | "reword" | "r" | "edit" | "e" | "squash" | "s" | "fixup"
            | "f" => {
                let commit = words.find(|word| !word.starts_with('-'));
                commits.push(commit.filter(|commit| is_commit(commit))?);
            }
            "exec" | "x" | "break" | "b" | "drop" | "d" | "noop" | "update-ref" | "u" => {}
            _ => return None,
        }
    }
    Some((commits, are_plain))
}

/// Identificatori completi. Fallisce se uno non è un commit.
async fn resolve(
    git: &Git,
    repository: &RepositoryLayout,
    names: &[&str],
) -> Result<Vec<CommitId>, GitError> {
    const COMMAND: &str = "rev-list";
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let reading = git.reading(repository, COMMAND, ["--no-walk=unsorted", "--stdin"]);
    let input = names.join("\n").into_bytes();
    let output = reading.about(input).output().await?;
    let output = String::from_utf8_lossy(&output);
    let commits = output.lines().map(CommitId::parse);
    commits
        .collect::<Option<_>>()
        .ok_or_else(|| GitError::InvalidOutput {
            command: COMMAND,
            reason: format!("unexpected answer {output:?}"),
        })
}

/// Commit nominati in un elenco, in qualunque passo.
pub fn commits_in(steps: &str) -> impl Iterator<Item = &str> {
    let words = steps
        .lines()
        .flat_map(|step| step.split_whitespace().skip(1).take(2));
    words.filter(|word| is_commit(word))
}

fn is_commit(word: &str) -> bool {
    (4..=64).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::{commits_in, commits_to_apply, read_list, without_first};

    #[test]
    fn commits_are_found_in_every_step() {
        let steps = "pick 1a2b3c4 Title\nmerge -C 5d6e7f8 topic # x\nexec cafe --now\n# 9999999\nlabel onto\n";
        let commits: Vec<_> = commits_in(steps).collect();
        // Una parola che somiglia a un commit costa solo una ricerca in più.
        assert_eq!(commits, ["1a2b3c4", "5d6e7f8", "cafe", "9999999"]);
    }

    #[test]
    fn a_step_that_leads_elsewhere_is_never_ignored() {
        let list = "pick 1a2b3c4 Title\nfixup -C 5d6e7f8 # x\nexec npm test\n\n# comment\nupdate-ref refs/heads/x\n";
        let expected = vec!["1a2b3c4", "5d6e7f8"];
        assert_eq!(commits_to_apply(list), Some((expected, false)));
        for step in [
            "reset evil",
            "merge -C 1a2b3c4 topic",
            "label onto",
            "pick main",
            "future",
        ] {
            assert_eq!(commits_to_apply(step), None, "{step}");
        }
        let series = "# comment\npick 1a2b3c4 One\npick 5d6e7f8 Two\n";
        assert_eq!(without_first(series), "pick 5d6e7f8 Two");
        assert_eq!(
            commits_to_apply(series),
            Some((vec!["1a2b3c4", "5d6e7f8"], true))
        );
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
