//! Lettura della storia.

use std::collections::HashSet;
use std::path::{Component, Path};
use std::sync::Arc;

use talea_core::history::{CommitKind, LoggedCommit};
use talea_core::{CommitId, RepositoryLayout};

use crate::error::GitError;
use crate::runner::Git;

/// Comando interno di git: a differenza di `log` ignora le impostazioni del repository, che
/// potrebbero avviare un programma per verificare le firme.
const COMMAND: &str = "rev-list";

const FIELDS: usize = 5;
const ARGUMENTS: &[&str] = &[
    "--no-commit-header",
    "--format=%H%x00%P%x00%an%x00%ct%x00%s%x00",
    "--stdin",
];

/// Legge i commit che si raggiungono da `tips` ma non da `known`, e li consegna mentre arrivano.
///
/// Arrivano dal più recente, ma con orologi sbagliati un genitore può precedere un figlio.
pub async fn read_history(
    git: &Git,
    repository: &RepositoryLayout,
    tips: &[CommitId],
    known: &[CommitId],
    mut receive: impl FnMut(Vec<LoggedCommit>),
) -> Result<(), GitError> {
    if tips.is_empty() {
        return Ok(());
    }
    let included = tips.iter().map(|tip| format!("{tip}\n"));
    let excluded = known.iter().map(|commit| format!("^{commit}\n"));
    let input: String = included.chain(excluded).collect();
    let mut parser = HistoryParser::default();
    let mut outcome = Ok(());
    git.read_streaming(repository, COMMAND, ARGUMENTS, input.into_bytes(), |part| {
        if outcome.is_ok() {
            outcome = parser.push(part).map(&mut receive);
        }
    })
    .await?;
    outcome?;
    parser.finish()
}

/// Commit che cambiano un file o una cartella, fra quelli che si raggiungono da `tips`.
///
/// Un merge compare solo se il suo contenuto è diverso da quello di ogni genitore: di solito porta
/// modifiche già fatte in altri commit. Mancano le modifiche di un branch poi annullate dal merge.
pub async fn read_commits_changing(
    git: &Git,
    repository: &RepositoryLayout,
    tips: &[CommitId],
    path: &str,
) -> Result<Vec<CommitId>, GitError> {
    if tips.is_empty() || !is_inside(path) {
        return Ok(Vec::new());
    }
    let arguments = ["--stdin", "--", path];
    let tips: Vec<_> = tips.iter().map(CommitId::to_string).collect();
    let input = tips.join("\n");
    let mut output = Vec::new();
    git.read_streaming(
        repository,
        COMMAND,
        &arguments,
        input.into_bytes(),
        |part| {
            output.extend_from_slice(part);
        },
    )
    .await?;
    let output = String::from_utf8_lossy(&output);
    output.lines().map(parse_id).collect()
}

/// Git rifiuta con un errore i percorsi fuori dal repository: nessun commit può cambiarli.
fn is_inside(path: &str) -> bool {
    let mut parts = Path::new(path).components();
    parts.all(|part| matches!(part, Component::Normal(_)))
}

/// Ricompone i commit da pezzi di output tagliati in un punto qualsiasi.
#[derive(Debug, Default)]
struct HistoryParser {
    /// Inizio di un commit di cui manca il resto.
    incomplete: Vec<u8>,
    /// Gli stessi autori tornano di continuo: ogni nome si tiene una volta sola.
    authors: HashSet<Arc<str>>,
}

impl HistoryParser {
    fn push(&mut self, part: &[u8]) -> Result<Vec<LoggedCommit>, GitError> {
        self.incomplete.extend_from_slice(part);
        let mut received = std::mem::take(&mut self.incomplete);
        let mut rest = received.as_slice();
        let mut commits = Vec::new();
        while let Some((fields, after)) = split_record(rest) {
            commits.push(self.parse(fields)?);
            rest = after;
        }
        let consumed = received.len() - rest.len();
        received.drain(..consumed);
        self.incomplete = received;
        Ok(commits)
    }

    fn finish(self) -> Result<(), GitError> {
        if self.incomplete.trim_ascii().is_empty() {
            Ok(())
        } else {
            Err(unexpected("the last commit is incomplete"))
        }
    }

    fn parse(&mut self, fields: [&[u8]; FIELDS]) -> Result<LoggedCommit, GitError> {
        let [id, parents, author, committed_at, subject] = fields.map(String::from_utf8_lossy);
        let parents = parents.split_ascii_whitespace().map(parse_id);
        Ok(LoggedCommit {
            id: parse_id(id.trim_start())?,
            parents: parents.collect::<Result<_, _>>()?,
            author: self.shared_author(&author),
            committed_at: committed_at
                .parse()
                .map_err(|_| unexpected(&format!("{committed_at:?} is not a time")))?,
            subject: subject.into(),
            kind: CommitKind::Ordinary,
        })
    }

    fn shared_author(&mut self, name: &str) -> Arc<str> {
        if let Some(author) = self.authors.get(name) {
            return Arc::clone(author);
        }
        let author: Arc<str> = name.into();
        self.authors.insert(Arc::clone(&author));
        author
    }
}

/// Primo commit completo e ciò che lo segue. Ogni campo finisce con uno zero.
fn split_record(content: &[u8]) -> Option<([&[u8]; FIELDS], &[u8])> {
    let mut rest = content;
    let mut fields = [content; FIELDS];
    for field in &mut fields {
        let end = rest.iter().position(|byte| *byte == 0)?;
        *field = &rest[..end];
        rest = &rest[end + 1..];
    }
    Some((fields, rest))
}

fn parse_id(text: &str) -> Result<CommitId, GitError> {
    CommitId::parse(text).ok_or_else(|| unexpected(&format!("{text:?} is not a commit")))
}

fn unexpected(reason: &str) -> GitError {
    GitError::InvalidOutput {
        command: COMMAND,
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::HistoryParser;

    const FIRST: &str = "1111111111111111111111111111111111111111";
    const SECOND: &str = "2222222222222222222222222222222222222222";

    fn output() -> String {
        format!(
            "{SECOND}\0{FIRST} {SECOND}\0Zoë\0200\0Perché è così 🌱\0\n{FIRST}\0\0Zoë\0100\0\0\n"
        )
    }

    /// L'output arriva a pezzi: il risultato non deve dipendere da dove viene tagliato.
    #[test]
    fn commits_are_the_same_wherever_the_output_is_cut() {
        let output = output();
        for cut in 0..=output.len() {
            let mut parser = HistoryParser::default();
            let (start, end) = output.as_bytes().split_at(cut);
            let mut commits = parser.push(start).unwrap();
            commits.extend(parser.push(end).unwrap());
            parser.finish().unwrap();

            let [merge, root] = commits.as_slice() else {
                panic!("two commits expected, found {commits:?}");
            };
            assert_eq!(merge.id.to_string(), SECOND);
            assert_eq!(merge.parents.len(), 2);
            assert_eq!(&*merge.subject, "Perché è così 🌱");
            assert_eq!(merge.committed_at, 200);
            assert_eq!(root.parents, []);
            assert_eq!(&*root.subject, "");
            assert_eq!(root.author, merge.author);
        }
    }

    #[test]
    fn truncated_output_is_an_error() {
        let mut parser = HistoryParser::default();
        parser.push(&output().as_bytes()[..60]).unwrap();
        assert!(parser.finish().is_err());
    }
}
