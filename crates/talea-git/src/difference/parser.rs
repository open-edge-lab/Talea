//! Interpretazione del formato `--patch`.

use std::hash::{DefaultHasher, Hasher};

use talea_core::{DifferencePart, DifferenceVersion, FileDifference, PartKind, PatchLine};

/// Differenza di un solo file, con i byte esatti delle sue righe.
#[derive(Debug, Default)]
pub struct Patch<'a> {
    pub lines: Vec<PatchLine<'a>>,
    /// Manca se prima il file non c'era.
    pub old_mode: Option<FileMode>,
    /// Manca se il file è stato eliminato.
    pub new_mode: Option<FileMode>,
    pub is_binary: bool,
}

/// Che tipo di file git ha registrato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileMode {
    Regular,
    Executable,
    Link,
    Submodule,
}

impl FileMode {
    fn parse(mode: &[u8]) -> Option<Self> {
        let known = [Self::Regular, Self::Executable, Self::Link, Self::Submodule];
        known
            .into_iter()
            .find(|known| known.as_str().as_bytes() == mode)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Regular => "100644",
            Self::Executable => "100755",
            Self::Link => "120000",
            Self::Submodule => "160000",
        }
    }

    fn has_lines(self) -> bool {
        matches!(self, Self::Regular | Self::Executable)
    }
}

impl<'a> Patch<'a> {
    pub fn parse(output: &'a [u8]) -> Self {
        let mut patch = Self::default();
        // L'ultimo pezzo dopo l'ultimo a capo non è una riga.
        let output = output.strip_suffix(b"\n").unwrap_or(output);
        let mut is_in_content = false;
        for line in output.split(|byte| *byte == b'\n') {
            if line.starts_with(b"@@ ") {
                is_in_content = true;
            } else if !is_in_content {
                patch.read_heading(line);
            } else if !patch.read_line(line) {
                // Una nuova intestazione chiude la parte che interessa.
                break;
            }
        }
        patch
    }

    /// Vero se è una differenza fra righe, di cui se ne possono scegliere alcune.
    pub fn has_choices(&self) -> bool {
        let mut modes = self.old_mode.into_iter().chain(self.new_mode);
        !self.lines.is_empty() && !self.is_binary && modes.all(FileMode::has_lines)
    }

    /// Prima delle righe interessano solo i tipi di file: i nomi arrivano dall'elenco.
    fn read_heading(&mut self, line: &[u8]) {
        let mode_after = |start: &[u8]| line.strip_prefix(start).and_then(FileMode::parse);
        if line.starts_with(b"index ") {
            // Senza un cambio di tipo è scritto qui, dopo gli identificatori.
            let mode = line.rsplit(|byte| *byte == b' ').next();
            let mode = mode.and_then(FileMode::parse);
            self.old_mode = self.old_mode.or(mode);
            self.new_mode = self.new_mode.or(mode);
        } else if let Some(mode) = mode_after(b"old mode ").or(mode_after(b"deleted file mode ")) {
            self.old_mode = Some(mode);
        } else if let Some(mode) = mode_after(b"new mode ").or(mode_after(b"new file mode ")) {
            self.new_mode = Some(mode);
        } else if line.starts_with(b"Binary files ") || line == b"GIT binary patch" {
            self.is_binary = true;
        }
    }

    fn read_line(&mut self, line: &'a [u8]) -> bool {
        let (kind, text) = match line.split_first() {
            Some((b'+', text)) => (PartKind::Added, text),
            Some((b'-', text)) => (PartKind::Removed, text),
            Some((b' ', text)) => (PartKind::Same, text),
            // Con `diff.suppressBlankEmpty` una riga vuota uguale perde anche lo spazio iniziale.
            None => (PartKind::Same, line),
            Some((b'\\', _)) => {
                // "No newline at end of file" riguarda la riga appena letta.
                if let Some(last) = self.lines.last_mut() {
                    last.ends_with_newline = false;
                }
                return true;
            }
            Some(_) => return false,
        };
        self.lines.push(PatchLine {
            kind,
            text,
            ends_with_newline: true,
        });
        true
    }
}

/// Vero se la versione formata da queste righe finisce con un a capo.
fn ends_with_newline(lines: &[PatchLine<'_>], other: PartKind) -> bool {
    let last = lines.iter().rfind(|line| line.kind != other);
    last.is_none_or(|line| line.ends_with_newline)
}

/// Trasforma la differenza di un solo file. Con `version` se ne potranno scegliere le righe.
pub fn describe(patch: &Patch<'_>, version: Option<DifferenceVersion>) -> FileDifference {
    if patch.is_binary {
        return FileDifference::Binary;
    }
    if patch.lines.is_empty() {
        return FileDifference::SameContent;
    }
    let mut parts: Vec<DifferencePart> = Vec::new();
    for line in &patch.lines {
        let text = String::from_utf8_lossy(line.text).into_owned();
        match parts.last_mut() {
            Some(part) if part.kind == line.kind => part.lines.push(text),
            _ => parts.push(DifferencePart {
                kind: line.kind,
                lines: vec![text],
            }),
        }
    }
    FileDifference::Text {
        parts,
        old_ends_with_newline: ends_with_newline(&patch.lines, PartKind::Added),
        new_ends_with_newline: ends_with_newline(&patch.lines, PartKind::Removed),
        version: version.filter(|_| patch.has_choices()),
    }
}

/// Riassunto di una differenza così come la scrive git, o del contenuto di un file nuovo.
pub fn version_of(content: &[u8]) -> DifferenceVersion {
    let mut hasher = DefaultHasher::new();
    hasher.write(content);
    DifferenceVersion(format!("{:016x}", hasher.finish()))
}

#[cfg(test)]
mod tests {
    use talea_core::{FileDifference, PartKind};

    use super::{FileMode, Patch, describe, version_of};

    fn read(output: &[u8]) -> FileDifference {
        describe(&Patch::parse(output), Some(version_of(output)))
    }

    fn shape(output: &str) -> Vec<(PartKind, Vec<String>)> {
        match read(output.as_bytes()) {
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
            } = read(output.as_bytes())
            else {
                panic!("text expected");
            };
            assert_eq!((old_ends_with_newline, new_ends_with_newline), (old, new));
        }
    }

    #[test]
    fn differences_without_lines_are_recognised() {
        let binary = b"diff --git a/x b/x\nBinary files a/x and b/x differ\n";
        assert_eq!(read(binary), FileDifference::Binary);
        let mode = b"diff --git a/x b/x\nold mode 100644\nnew mode 100755\n";
        assert_eq!(read(mode), FileDifference::SameContent);
        assert_eq!(read(b""), FileDifference::SameContent);
    }

    #[test]
    fn kinds_of_file_are_read_from_the_heading() {
        for (heading, old, new, has_choices) in [
            (
                "index 1..2 100755",
                Some(FileMode::Executable),
                Some(FileMode::Executable),
                true,
            ),
            (
                "old mode 100644\nnew mode 100755\nindex 1..2",
                Some(FileMode::Regular),
                Some(FileMode::Executable),
                true,
            ),
            (
                "new file mode 100644\nindex 0..2",
                None,
                Some(FileMode::Regular),
                true,
            ),
            (
                "deleted file mode 120000\nindex 1..0",
                Some(FileMode::Link),
                None,
                false,
            ),
            (
                "index 1..2 160000",
                Some(FileMode::Submodule),
                Some(FileMode::Submodule),
                false,
            ),
        ] {
            let output =
                format!("diff --git a/x b/x\n{heading}\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b\n");
            let patch = Patch::parse(output.as_bytes());
            assert_eq!((patch.old_mode, patch.new_mode), (old, new), "{heading}");
            assert_eq!(patch.has_choices(), has_choices, "{heading}");
        }
    }
}
