//! Lettura della storia.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use talea_core::history::{Author, CommitKind, LoggedCommit};
use talea_core::{CommitId, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::runner::Git;
use crate::text::parse_time;

/// Comando interno di git: a differenza di `log` ignora le impostazioni del repository, che
/// potrebbero avviare un programma per verificare le firme.
const COMMAND: &str = "rev-list";

const FIELDS: usize = 6;
const AUTHOR: usize = 2;
const EMAIL: usize = 3;
const SUBJECT: usize = 5;

/// Byte che si conservano di un titolo e di un autore. In un elenco non serve di più, e un titolo
/// enorme occuperebbe memoria e schermo a ogni commit.
const LONGEST_TEXT: usize = 1_000;

const ARGUMENTS: &[&str] = &[
    "--no-commit-header",
    "--format=%H%x00%P%x00%an%x00%ae%x00%ct%x00%s%x00",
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
    let reading = git.reading(repository, COMMAND, ARGUMENTS);
    let reading = reading.about(input.into_bytes()).stream(|part| {
        if outcome.is_ok() {
            outcome = parser.push(part).map(&mut receive);
        }
    });
    reading.await?;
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
    path: &RepositoryPath,
) -> Result<Vec<CommitId>, GitError> {
    if tips.is_empty() {
        return Ok(Vec::new());
    }
    let arguments = ["--stdin", "--", path.as_str()];
    let tips: Vec<_> = tips.iter().map(CommitId::to_string).collect();
    let input = tips.join("\n");
    let reading = git.reading(repository, COMMAND, arguments);
    let output = reading.about(input.into_bytes()).output().await?;
    let output = String::from_utf8_lossy(&output);
    output.lines().map(parse_id).collect()
}

/// Ricompone i commit da pezzi di output tagliati in un punto qualsiasi.
#[derive(Debug, Default)]
struct HistoryParser {
    /// Campi del commit in arrivo. Ognuno finisce con uno zero.
    fields: [Vec<u8>; FIELDS],
    /// Quale campo sta arrivando.
    current: usize,
    /// Gli stessi autori tornano di continuo: ognuno si tiene una volta sola. Si ritrovano da ciò che scrive git.
    authors: HashMap<Vec<u8>, Arc<Author>>,
    /// Nome ed email dell'autore in arrivo.
    author: Vec<u8>,
}

impl HistoryParser {
    fn push(&mut self, part: &[u8]) -> Result<Vec<LoggedCommit>, GitError> {
        let mut commits = Vec::new();
        let mut rest = part;
        while let Some(end) = rest.iter().position(|byte| *byte == 0) {
            self.extend_field(&rest[..end]);
            rest = &rest[end + 1..];
            self.current += 1;
            if self.current == FIELDS {
                commits.push(self.take_commit()?);
            }
        }
        self.extend_field(rest);
        Ok(commits)
    }

    fn finish(self) -> Result<(), GitError> {
        let [first, ..] = &self.fields;
        if self.current == 0 && first.trim_ascii().is_empty() {
            Ok(())
        } else {
            Err(unexpected("the last commit is incomplete"))
        }
    }

    fn extend_field(&mut self, part: &[u8]) {
        let field = &mut self.fields[self.current];
        let room = match self.current {
            AUTHOR | EMAIL | SUBJECT => LONGEST_TEXT.saturating_sub(field.len()),
            _ => part.len(),
        };
        field.extend_from_slice(&part[..part.len().min(room)]);
    }

    fn take_commit(&mut self) -> Result<LoggedCommit, GitError> {
        self.current = 0;
        let author = self.take_author();
        let [id, parents, _, _, committed_at, subject] = self.fields.each_ref();
        let parents = text(parents);
        let commit = LoggedCommit {
            id: parse_id(text(id).trim_start())?,
            parents: parents
                .split_ascii_whitespace()
                .map(parse_id)
                .collect::<Result<_, _>>()?,
            author,
            committed_at: parse_time(&text(committed_at)),
            subject: text(subject).into(),
            kind: CommitKind::Ordinary,
        };
        for field in &mut self.fields {
            field.clear();
        }
        Ok(commit)
    }
}

impl HistoryParser {
    fn take_author(&mut self) -> Arc<Author> {
        let (name, email) = (&self.fields[AUTHOR], &self.fields[EMAIL]);
        self.author.clear();
        self.author.extend_from_slice(name);
        self.author.push(0);
        self.author.extend_from_slice(email);
        if let Some(author) = self.authors.get(self.author.as_slice()) {
            return Arc::clone(author);
        }
        let author = Arc::new(Author {
            name: text(name).into(),
            email: text(email).into(),
        });
        self.authors
            .insert(self.author.clone(), Arc::clone(&author));
        author
    }
}

/// Testo di un campo. Se è stato accorciato a metà di un carattere, ne toglie il pezzo rimasto.
fn text(field: &[u8]) -> Cow<'_, str> {
    let mut text = String::from_utf8_lossy(field);
    if field.len() == LONGEST_TEXT && text.ends_with(char::REPLACEMENT_CHARACTER) {
        text.to_mut().pop();
    }
    text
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
    use std::sync::Arc;

    use super::HistoryParser;

    const FIRST: &str = "1111111111111111111111111111111111111111";
    const SECOND: &str = "2222222222222222222222222222222222222222";

    fn output() -> String {
        format!(
            "{SECOND}\0{FIRST} {SECOND}\0Zoë\0zoe@example.com\0200\0Perché è così 🌱\0\n{FIRST}\0\0Zoë\0zoe@example.com\0100\0\0\n"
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
            assert_eq!(&*root.author.email, "zoe@example.com");
            // Lo stesso autore si tiene una volta sola.
            assert!(Arc::ptr_eq(&root.author, &merge.author));
        }
    }

    /// Un commit può avere un titolo di decine di megabyte e una data senza senso.
    #[test]
    fn absurd_commits_are_shortened_and_not_refused() {
        let subject = "però ".repeat(10_000);
        let output = format!("{FIRST}\0\0Zoë\0\0\0{subject}\0\n{SECOND}\0\0Zoë\0\0200\0Next\0\n");
        let mut parser = HistoryParser::default();
        let mut commits = Vec::new();
        for part in output.as_bytes().chunks(7) {
            commits.extend(parser.push(part).unwrap());
        }
        parser.finish().unwrap();

        let [absurd, next] = commits.as_slice() else {
            panic!("two commits expected, found {}", commits.len());
        };
        assert!(subject.starts_with(&*absurd.subject));
        assert!((990..=1000).contains(&absurd.subject.len()));
        assert_eq!(absurd.committed_at, 0);
        assert_eq!((&*next.subject, next.committed_at), ("Next", 200));
    }

    #[test]
    fn truncated_output_is_an_error() {
        let mut parser = HistoryParser::default();
        parser.push(&output().as_bytes()[..60]).unwrap();
        assert!(parser.finish().is_err());
    }
}
