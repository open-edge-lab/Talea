//! Differenze nel contenuto di un file.

use schemars::JsonSchema;
use serde::Serialize;

use crate::selection::DifferenceVersion;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum FileDifference {
    /// Il file intero, diviso in parti uguali, tolte e aggiunte nell'ordine in cui compaiono.
    Text {
        parts: Vec<DifferencePart>,
        /// Falso se l'ultima riga di prima non andava a capo.
        old_ends_with_newline: bool,
        new_ends_with_newline: bool,
        /// Da indicare per agire su alcune righe. Manca quando non si può, per esempio in un commit.
        version: Option<DifferenceVersion>,
    },
    Binary,
    /// Più grande di quanto valga la pena mostrare.
    TooLarge,
    /// Stesso contenuto: è cambiato altro, come il nome o il permesso di esecuzione.
    SameContent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DifferencePart {
    pub kind: PartKind,
    /// Righe senza il carattere di fine riga. Con le righe di Windows resta il `\r` finale.
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PartKind {
    Same,
    Removed,
    Added,
}

impl FileDifference {
    /// Differenza di un file che prima non c'era.
    pub fn of_new_file(content: &[u8], version: Option<DifferenceVersion>) -> Self {
        if content.is_empty() {
            return Self::SameContent;
        }
        if is_binary(content) {
            return Self::Binary;
        }
        let text = String::from_utf8_lossy(content);
        let ends_with_newline = text.ends_with('\n');
        let text = text.strip_suffix('\n').unwrap_or(&text);
        Self::Text {
            parts: vec![DifferencePart {
                kind: PartKind::Added,
                lines: text.split('\n').map(str::to_owned).collect(),
            }],
            old_ends_with_newline: true,
            new_ends_with_newline: ends_with_newline,
            version,
        }
    }
}

/// Stessa regola di git: è binario ciò che contiene uno zero all'inizio.
pub fn is_binary(content: &[u8]) -> bool {
    const CHECKED_BYTES: usize = 8000;
    content.iter().take(CHECKED_BYTES).any(|byte| *byte == 0)
}

#[cfg(test)]
mod tests {
    use super::{FileDifference, PartKind};

    #[test]
    fn new_file_is_added_line_by_line() {
        for (content, expected, ends_with_newline) in [
            ("uno\ndue\n", vec!["uno", "due"], true),
            ("uno\r\ndue", vec!["uno\r", "due"], false),
            ("\n", vec![""], true),
        ] {
            let FileDifference::Text {
                parts,
                new_ends_with_newline,
                ..
            } = FileDifference::of_new_file(content.as_bytes(), None)
            else {
                panic!("{content:?} is text");
            };
            assert_eq!(parts[0].kind, PartKind::Added);
            assert_eq!(parts[0].lines, expected);
            assert_eq!(new_ends_with_newline, ends_with_newline);
        }
    }

    #[test]
    fn files_without_lines_are_recognised() {
        let binary = FileDifference::of_new_file(b"\x89PNG\0\x01", None);
        assert_eq!(binary, FileDifference::Binary);
        assert_eq!(
            FileDifference::of_new_file(b"", None),
            FileDifference::SameContent
        );
    }
}
