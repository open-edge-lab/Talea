//! Il messaggio del commit su cui si è fermata un'operazione, quando git lo rovinerebbe.
//!
//! Dopo un conflitto git fa rileggere il messaggio, e toglie le righe che cominciano con `#` come se fossero commenti
//! suoi. Di `#42 Fix the pump` non resterebbe nulla, e senza titolo non si potrebbe nemmeno andare avanti. Allora quel
//! commit lo registra Talea, con le parole dell'utente.

use talea_core::{CommitId, PausedOperation, RepositoryLayout};
use tokio_util::sync::CancellationToken;

use crate::discard::is_stage_empty;
use crate::error::GitError;
use crate::head::read_head;
use crate::runner::{Answer, ChangingGit, Git};
use crate::settings::read_settings;
use crate::steps::read_list;

/// Il messaggio come lo ha preparato git, durante un rebase e durante una copia.
const OF_REBASE: &str = "rebase-merge/message";
const OF_COPY: &str = "MERGE_MSG";
/// C'è se il rebase aspetta che si corregga un commit che è già nel branch (`edit`): dice quale.
const CORRECTED: &str = "rebase-merge/amend";

/// Registra il commit, se git ne rovinerebbe il messaggio. Niente se ci può pensare lui.
pub async fn register_as_written(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    paused: &PausedOperation,
    interruption: &CancellationToken,
) -> Result<Option<Answer>, GitError> {
    let (commit, place) = match paused {
        PausedOperation::Rebase {
            commit: Some(commit),
            ..
        } => (*commit, OF_REBASE),
        PausedOperation::CherryPick {
            commit: Some(commit),
            ..
        } => (*commit, OF_COPY),
        _ => return Ok(None),
    };
    let written = read_message(git.reader(), repository, commit).await?;
    if place == OF_COPY && std::str::from_utf8(&written).is_err() {
        // È scritto in un'altra codifica (`i18n.commitEncoding`): riscrivendolo si rovinerebbero gli accenti.
        return Ok(None);
    }
    let written = String::from_utf8_lossy(&written);
    let written = written.trim_end();
    // Di solito finisce qui, senza chiedere altro.
    let may_be_a_mark = |line: &str| line.starts_with(|first: char| first.is_ascii_punctuation());
    if !written.lines().any(may_be_a_mark) {
        return Ok(None);
    }
    let mark = read_mark(git.reader(), repository).await?;
    let proposed = read_list(repository.git_dir(), place).await?;
    let proposed = proposed.unwrap_or_default();
    if !written.lines().any(|line| line.starts_with(&mark))
        || is_stage_empty(git.reader(), repository).await
    {
        return Ok(None);
    }
    let Some(added) = added_by_git(&proposed, written, &mark) else {
        return Ok(None);
    };
    let whole = "--cleanup=whitespace";
    let change = if place == OF_COPY {
        let message = format!("{written}{added}\n").into_bytes();
        git.change(repository, "commit", ["--file=-", whole])
            .about(message)
    } else if added.is_empty() {
        let commit = format!("--reuse-message={commit}");
        // Come fa git in un rebase: nessun hook giudica di nuovo un commit che c'era già.
        let mut arguments = vec!["--no-verify", whole, &commit];
        if let Some(corrected) = read_list(repository.git_dir(), CORRECTED).await? {
            let head = read_head(git.reader(), repository).await?.commit();
            if head.is_none() || head != CommitId::parse(corrected.trim()) {
                return Ok(None);
            }
            arguments.push("--amend");
        }
        git.change(repository, "commit", arguments)
            .recorded_as("rebase (continue)".to_owned())
    } else {
        return Ok(None);
    };
    let change = change.leaving_nested_alone().interruptible(interruption);
    change.answer().await.map(Some)
}

/// Ciò che ha aggiunto git in fondo al messaggio, senza i commenti: per esempio da dove viene una copia. Niente se il
/// messaggio è un altro, come quando si uniscono due commit.
fn added_by_git(proposed: &str, written: &str, mark: &str) -> Option<String> {
    let added = proposed.strip_prefix(written)?;
    if !added.is_empty() && !added.starts_with(['\n', '\r']) {
        return None;
    }
    let lines = added.lines().filter(|line| !line.starts_with(mark));
    let lines: Vec<_> = lines.collect();
    Some(lines.join("\n").trim_end().to_owned())
}

/// Titolo che git darebbe al commit con cui si conclude un'unione, una copia o un commit contrario.
pub async fn read_proposed_title(
    repository: &RepositoryLayout,
) -> Result<Option<String>, GitError> {
    let message = read_list(repository.git_dir(), OF_COPY).await?;
    Ok(message.as_deref().and_then(title_of))
}

/// Il primo capoverso su una riga sola, come lo mostra git. Qui le righe con `#` sono commenti suoi.
fn title_of(message: &str) -> Option<String> {
    let lines = message.lines().filter(|line| !line.starts_with('#'));
    let lines = lines.map(str::trim).skip_while(|line| line.is_empty());
    let title: Vec<_> = lines.take_while(|line| !line.is_empty()).collect();
    (!title.is_empty()).then(|| title.join(" "))
}

/// Con che cosa comincia un commento, per git.
async fn read_mark(git: &Git, repository: &RepositoryLayout) -> Result<String, GitError> {
    let settings = read_settings(git, repository).await?;
    let is_about_marks = |key: &str| ["core.commentchar", "core.commentstring"].contains(&key);
    let chosen = settings.iter().rfind(|it| is_about_marks(&it.key));
    let chosen = chosen.map_or("", |it| it.value.as_str());
    // Con `auto` git ne cerca uno che nel messaggio non c'è, ma i suoi li ha già scritti così.
    let is_usual = chosen.is_empty() || chosen == "auto";
    Ok(if is_usual { "#" } else { chosen }.to_owned())
}

async fn read_message(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
) -> Result<Vec<u8>, GitError> {
    let commit = commit.to_string();
    let arguments = [
        "--no-commit-header",
        "--max-count=1",
        "--format=%B",
        &commit,
    ];
    let reading = git.reading(repository, "rev-list", arguments);
    reading.output().await
}

#[cfg(test)]
mod tests {
    use super::{added_by_git, title_of};

    #[test]
    fn what_git_adds_is_told_apart() {
        let conflicts = "\n# Conflicts:\n#\tshared.txt\n";
        let origin = "\n(cherry picked from commit 1234567)\n";
        let cases = [
            ("#42 Mine\n".to_owned(), Some("")),
            (format!("#42 Mine\n{conflicts}"), Some("")),
            (
                format!("#42 Mine\n{origin}{conflicts}"),
                Some("\n\n(cherry picked from commit 1234567)"),
            ),
            ("#42 Mine too\n".to_owned(), None),
            (
                "# This is a combination of 2 commits.\n#42 Mine\n".to_owned(),
                None,
            ),
            (String::new(), None),
        ];
        for (proposed, expected) in cases {
            let added = added_by_git(&proposed, "#42 Mine", "#");
            assert_eq!(added.as_deref(), expected, "{proposed:?}");
        }
    }

    #[test]
    fn a_title_is_the_first_paragraph() {
        let merge = "Merge branch 'topic'\n\n# Conflicts:\n#\tshared.txt\n";
        assert_eq!(title_of(merge).as_deref(), Some("Merge branch 'topic'"));
        assert_eq!(title_of("\nOne\ntwo \n\nBody").as_deref(), Some("One two"));
        assert_eq!(title_of("# Only comments\n"), None);
    }
}
