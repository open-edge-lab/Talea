//! Elenchi di file cambiati, nelle forme `--raw` e `--numstat`.

use talea_core::{ChangeKind, ChangedLines, FileChange, LineCount};

use crate::error::GitError;

/// Per ogni file `:100644 100644 <prima> <dopo> <stato>`, poi il percorso. Le rinomine hanno due
/// percorsi, prima il vecchio.
pub fn parse_raw_changes(
    command: &'static str,
    output: &[u8],
) -> Result<Vec<FileChange>, GitError> {
    let output = String::from_utf8_lossy(output);
    let mut fields = output.split_terminator('\0');
    let mut changes = Vec::new();
    while let Some(description) = fields.next() {
        let unexpected = || unexpected(command, description);
        let status = description.rsplit(' ').next().unwrap_or_default();
        let mut next_path = || fields.next().map(str::to_owned).ok_or_else(unexpected);
        let first = next_path()?;
        let (change, path) = match status.as_bytes().first() {
            Some(b'A') => (ChangeKind::Added, first),
            Some(b'M') => (ChangeKind::Modified, first),
            Some(b'D') => (ChangeKind::Deleted, first),
            Some(b'T') => (ChangeKind::TypeChanged, first),
            Some(b'R') => (ChangeKind::Renamed { from: first }, next_path()?),
            Some(b'C') => (ChangeKind::Copied { from: first }, next_path()?),
            _ => return Err(unexpected()),
        };
        changes.push(FileChange { path, change });
    }
    Ok(changes)
}

/// Per ogni file `<aggiunte>\t<tolte>\t<percorso>`. Nelle rinomine il percorso è vuoto e seguono il
/// vecchio e il nuovo; nei file binari al posto dei numeri c'è un trattino.
pub fn parse_line_counts(command: &'static str, output: &[u8]) -> Result<Vec<LineCount>, GitError> {
    let output = String::from_utf8_lossy(output);
    let mut fields = output.split_terminator('\0');
    let mut counts = Vec::new();
    while let Some(description) = fields.next() {
        let unexpected = || unexpected(command, description);
        let mut parts = description.splitn(3, '\t');
        let mut next_part = || parts.next().ok_or_else(unexpected);
        let (added, removed, path) = (next_part()?, next_part()?, next_part()?);
        let path = if path.is_empty() {
            // Il percorso vecchio non serve: il conteggio appartiene al file com'è adesso.
            fields.nth(1).ok_or_else(unexpected)?
        } else {
            path
        };
        let lines = if added == "-" {
            None
        } else {
            let number = |text: &str| text.parse().map_err(|_| unexpected());
            Some(ChangedLines {
                added: number(added)?,
                removed: number(removed)?,
            })
        };
        counts.push(LineCount {
            path: path.to_owned(),
            lines,
        });
    }
    Ok(counts)
}

fn unexpected(command: &'static str, content: &str) -> GitError {
    GitError::InvalidOutput {
        command,
        reason: format!("unexpected file description {content:?}"),
    }
}
