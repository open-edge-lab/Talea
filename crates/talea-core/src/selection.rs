//! Scelta di singole righe di una differenza, e contenuto che ne risulta.
//!
//! Si lavora sui byte: un file può non essere in UTF-8, e le righe non scelte devono restare identiche.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::difference::PartKind;

/// Riga di una differenza che comprende il file intero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatchLine<'a> {
    pub kind: PartKind,
    /// Senza l'a capo. Con le righe di Windows resta il `\r` finale.
    pub text: &'a [u8],
    /// Falso solo per l'ultima riga di una versione che non termina con un a capo.
    pub ends_with_newline: bool,
}

/// Righe cambiate scelte dall'utente. I numeri partono da 1.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChosenLines {
    /// Fra quelle tolte, con il numero che hanno nella versione di prima.
    pub removed: BTreeSet<usize>,
    /// Fra quelle aggiunte, con il numero che hanno nella versione nuova.
    pub added: BTreeSet<usize>,
}

impl ChosenLines {
    pub fn count(&self) -> usize {
        self.removed.len() + self.added.len()
    }
}

/// Riconosce la differenza che l'utente aveva davanti quando ha scelto le righe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct DifferenceVersion(pub String);

/// Righe scelte, ritrovate nella differenza a cui appartengono.
#[derive(Debug)]
pub struct Selection<'a> {
    lines: Vec<(PatchLine<'a>, bool)>,
}

impl<'a> Selection<'a> {
    /// Niente se non è stata scelta alcuna riga, o se un numero non indica una riga cambiata.
    pub fn find(lines: &[PatchLine<'a>], chosen: &ChosenLines) -> Option<Self> {
        let (mut before, mut after, mut found) = (0, 0, 0);
        let lines = lines
            .iter()
            .map(|line| {
                before += usize::from(line.kind != PartKind::Added);
                after += usize::from(line.kind != PartKind::Removed);
                let is_chosen = match line.kind {
                    PartKind::Same => false,
                    PartKind::Removed => chosen.removed.contains(&before),
                    PartKind::Added => chosen.added.contains(&after),
                };
                found += usize::from(is_chosen);
                (*line, is_chosen)
            })
            .collect();
        let wanted = chosen.count();
        (wanted > 0 && wanted == found).then_some(Self { lines })
    }

    /// Vero se non resta fuori nessuna riga cambiata.
    pub fn is_everything(&self) -> bool {
        let mut lines = self.lines.iter();
        lines.all(|(line, is_chosen)| *is_chosen || line.kind == PartKind::Same)
    }

    /// Versione di prima, a cui si applicano solo le righe scelte.
    pub fn applied(&self) -> Vec<u8> {
        self.keep(|line, is_chosen| match line.kind {
            PartKind::Same => true,
            PartKind::Removed => !is_chosen,
            PartKind::Added => is_chosen,
        })
    }

    /// Versione nuova, da cui si tolgono solo le righe scelte.
    pub fn reverted(&self) -> Vec<u8> {
        self.keep(|line, is_chosen| match line.kind {
            PartKind::Same => true,
            PartKind::Removed => is_chosen,
            PartKind::Added => !is_chosen,
        })
    }

    fn keep(&self, is_kept: impl Fn(&PatchLine<'a>, bool) -> bool) -> Vec<u8> {
        let mut content = Content::with_newline(self.newline());
        for (line, is_chosen) in &self.lines {
            if is_kept(line, *is_chosen) {
                content.push(line.text, line.ends_with_newline);
            }
        }
        content.bytes
    }

    /// File di lavoro da cui si tolgono solo le righe scelte.
    ///
    /// `file` è il contenuto sul disco, che git può aver convertito prima di confrontarlo. Se la
    /// conversione non riguarda solo i fine riga non si sa quali siano le sue righe: niente.
    pub fn reverted_in_file(&self, file: &[u8]) -> Option<Vec<u8>> {
        let mut on_disk = file.split_inclusive(|byte| *byte == b'\n').peekable();
        // Le righe che tornano prendono i fine riga di quelle che hanno accanto.
        let mut is_converted = self.is_first_converted(on_disk.peek().copied());
        let newline = if is_converted {
            WINDOWS
        } else {
            self.newline()
        };
        let mut content = Content::with_newline(newline);
        for (line, is_chosen) in &self.lines {
            if line.kind == PartKind::Removed {
                if *is_chosen {
                    let is_windows = is_converted && line.ends_with_newline;
                    let ending: &[u8] = if is_windows { b"\r" } else { b"" };
                    content.push(&[line.text, ending].concat(), line.ends_with_newline);
                }
                continue;
            }
            let (text, ends_with_newline) = without_newline(on_disk.next()?);
            let is_line_converted = is_converted_from(text, line.text);
            let is_known = text == line.text || is_line_converted;
            if !is_known || ends_with_newline != line.ends_with_newline {
                return None;
            }
            if ends_with_newline {
                is_converted = is_line_converted;
            }
            if line.kind == PartKind::Same || !is_chosen {
                content.push(text, ends_with_newline);
            }
        }
        on_disk.next().is_none().then_some(content.bytes)
    }

    /// Come vanno a capo le righe confrontate, dalla prima che lo fa.
    fn newline(&self) -> &'static [u8] {
        let mut lines = self.lines.iter().map(|(line, _)| line);
        let first = lines.find(|line| line.ends_with_newline);
        first.map_or(b"\n", |line| newline_of(line.text))
    }

    fn is_first_converted(&self, on_disk: Option<&[u8]>) -> bool {
        let mut lines = self.lines.iter().map(|(line, _)| line);
        let first = lines.find(|line| line.kind != PartKind::Removed);
        first
            .zip(on_disk)
            .is_some_and(|(line, on_disk)| is_converted_from(without_newline(on_disk).0, line.text))
    }
}

const WINDOWS: &[u8] = b"\r\n";

fn newline_of(text: &[u8]) -> &'static [u8] {
    if text.ends_with(b"\r") {
        WINDOWS
    } else {
        b"\n"
    }
}

/// Vero se sul disco la riga ha in più solo il `\r` dei fine riga di Windows.
fn is_converted_from(on_disk: &[u8], text: &[u8]) -> bool {
    on_disk.strip_suffix(b"\r") == Some(text)
}

fn without_newline(line: &[u8]) -> (&[u8], bool) {
    line.strip_suffix(b"\n")
        .map_or((line, false), |text| (text, true))
}

/// File in costruzione.
struct Content {
    bytes: Vec<u8>,
    /// Come va a capo la riga precedente o, all'inizio, il resto del file.
    newline: &'static [u8],
    lacks_newline: bool,
}

impl Content {
    fn with_newline(newline: &'static [u8]) -> Self {
        Self {
            bytes: Vec::new(),
            newline,
            lacks_newline: false,
        }
    }

    fn push(&mut self, text: &[u8], ends_with_newline: bool) {
        if self.lacks_newline {
            // Una riga senza a capo può stare solo in fondo: se non lo è più, lo riprende.
            self.bytes.extend(self.newline);
        }
        self.bytes.extend(text);
        self.lacks_newline = !ends_with_newline;
        if ends_with_newline {
            self.bytes.push(b'\n');
            self.newline = newline_of(text);
        }
    }
}
