//! Interpretazione del formato `--patch`.

use talea_core::{DifferencePart, FileDifference, PartKind};

/// Trasforma la differenza di un solo file.
///
/// Del testo prima del primo `@@` interessa solo se il file è binario: nomi e permessi arrivano
/// dall'elenco dei file.
pub fn parse_difference(output: &[u8]) -> FileDifference {
    let mut reader = Reader::default();
    let mut lines = output.split(|byte| *byte == b'\n').peekable();
    let mut is_in_content = false;
    while let Some(line) = lines.next() {
        // L'ultimo pezzo dopo l'ultimo a capo non è una riga.
        if line.is_empty() && lines.peek().is_none() {
            break;
        }
        if line.starts_with(b"@@ ") {
            is_in_content = true;
        } else if is_in_content {
            // Una nuova intestazione chiude la parte che interessa.
            if !reader.read(line) {
                break;
            }
        } else if line.starts_with(b"Binary files ") || line == b"GIT binary patch" {
            return FileDifference::Binary;
        }
    }
    reader.finish()
}

#[derive(Debug, Default)]
struct Reader {
    parts: Vec<DifferencePart>,
    /// Lato dell'ultima riga, a cui si riferisce l'avviso sull'a capo mancante.
    last: Option<PartKind>,
    old_lacks_newline: bool,
    new_lacks_newline: bool,
}

impl Reader {
    fn read(&mut self, line: &[u8]) -> bool {
        let (kind, text) = match line.split_first() {
            Some((b'+', text)) => (PartKind::Added, text),
            Some((b'-', text)) => (PartKind::Removed, text),
            Some((b' ', text)) => (PartKind::Same, text),
            // Con `diff.suppressBlankEmpty` una riga vuota uguale perde anche lo spazio iniziale.
            None => (PartKind::Same, line),
            Some((b'\\', _)) => {
                self.old_lacks_newline |= self.last != Some(PartKind::Added);
                self.new_lacks_newline |= self.last != Some(PartKind::Removed);
                return true;
            }
            Some(_) => return false,
        };
        let text = String::from_utf8_lossy(text).into_owned();
        match self.parts.last_mut() {
            Some(part) if part.kind == kind => part.lines.push(text),
            _ => self.parts.push(DifferencePart {
                kind,
                lines: vec![text],
            }),
        }
        self.last = Some(kind);
        true
    }

    fn finish(self) -> FileDifference {
        if self.parts.is_empty() {
            return FileDifference::SameContent;
        }
        FileDifference::Text {
            parts: self.parts,
            old_ends_with_newline: !self.old_lacks_newline,
            new_ends_with_newline: !self.new_lacks_newline,
        }
    }
}

#[cfg(test)]
mod tests {
    use talea_core::{FileDifference, PartKind};

    use super::parse_difference;

    fn shape(output: &str) -> Vec<(PartKind, Vec<String>)> {
        match parse_difference(output.as_bytes()) {
            FileDifference::Text { parts, .. } => parts
                .into_iter()
                .map(|part| (part.kind, part.lines))
                .collect(),
            other => panic!("{other:?} is not text"),
        }
    }

    #[test]
    fn lines_are_grouped_in_the_order_they_appear() {
        let output = "diff --git a/x b/x\nindex 1..2 100644\n--- a/x\n+++ b/x\n@@ -1,4 +1,4 @@\n same\n\n-old\n+new\n+--- not a header\n last\n";
        let text = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect();
        assert_eq!(
            shape(output),
            [
                (PartKind::Same, text(&["same", ""])),
                (PartKind::Removed, text(&["old"])),
                (PartKind::Added, text(&["new", "--- not a header"])),
                (PartKind::Same, text(&["last"])),
            ]
        );
    }

    #[test]
    fn missing_final_newline_belongs_to_the_line_before() {
        for (content, old, new) in [
            ("-a\n\\ No newline at end of file\n+a\n", false, true),
            ("-a\n+a\n\\ No newline at end of file\n", true, false),
            ("-b\n a\n\\ No newline at end of file\n", false, false),
        ] {
            let output = format!("@@ -1 +1 @@\n{content}");
            let FileDifference::Text {
                old_ends_with_newline,
                new_ends_with_newline,
                ..
            } = parse_difference(output.as_bytes())
            else {
                panic!("text expected");
            };
            assert_eq!((old_ends_with_newline, new_ends_with_newline), (old, new));
        }
    }

    #[test]
    fn differences_without_lines_are_recognised() {
        let binary = b"diff --git a/x b/x\nBinary files a/x and b/x differ\n";
        assert_eq!(parse_difference(binary), FileDifference::Binary);
        let mode = b"diff --git a/x b/x\nold mode 100644\nnew mode 100755\n";
        assert_eq!(parse_difference(mode), FileDifference::SameContent);
        assert_eq!(parse_difference(b""), FileDifference::SameContent);
    }
}
