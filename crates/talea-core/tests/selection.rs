//! Scelta di righe su file inventati, confrontata con ciò che deve sempre valere.

// Anche le funzioni di appoggio fanno parte del test: se falliscono deve fallire.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use proptest::prelude::*;
use talea_core::{ChosenLines, PartKind, PatchLine, Selection};

const WORDS: [&[u8]; 7] = [
    b"a",
    b"",
    b"-- x",
    b"+y",
    b"\\ z",
    b"\xe8 non UTF-8",
    "però 🌱".as_bytes(),
];

/// Differenza inventata: righe, e se le due versioni finiscono con un a capo.
#[derive(Debug, Clone)]
struct Invented {
    lines: Vec<(PartKind, Vec<u8>)>,
    old_ends_with_newline: bool,
    new_ends_with_newline: bool,
}

impl Invented {
    fn patch(&self) -> Vec<PatchLine<'_>> {
        let last_of = |other: PartKind| self.lines.iter().rposition(|(kind, _)| *kind != other);
        let (last_old, last_new) = (last_of(PartKind::Added), last_of(PartKind::Removed));
        let lines = self.lines.iter().enumerate();
        lines
            .map(|(index, (kind, text))| {
                let lacks = |last, ends: bool| last == Some(index) && !ends;
                let lacks_in_old = lacks(last_old, self.old_ends_with_newline);
                let lacks_in_new = lacks(last_new, self.new_ends_with_newline);
                let lacks_newline = match kind {
                    PartKind::Removed => lacks_in_old,
                    PartKind::Added => lacks_in_new,
                    // Una riga uguale lo è anche nella fine: se manca, manca in tutte e due.
                    PartKind::Same => lacks_in_old && lacks_in_new,
                };
                PatchLine {
                    kind: *kind,
                    text,
                    // Una riga vuota senza a capo non esiste.
                    ends_with_newline: !lacks_newline || text.is_empty(),
                }
            })
            .collect()
    }

    /// Una delle due versioni, senza le righe che appartengono solo all'altra.
    fn version(&self, other: PartKind) -> Vec<u8> {
        let lines = self.patch().into_iter().filter(|line| line.kind != other);
        lines.flat_map(|line| bytes(&line)).collect()
    }
}

fn bytes(line: &PatchLine<'_>) -> Vec<u8> {
    let newline: &[u8] = if line.ends_with_newline { b"\n" } else { b"" };
    [line.text, newline].concat()
}

/// File di Windows che git confronta con altri fine riga.
fn converted() -> impl Strategy<Value = Invented> {
    let has_no_ending = |invented: &Invented| {
        let mut lines = invented.lines.iter();
        lines.all(|(_, text)| !text.ends_with(b"\r"))
    };
    invented().prop_filter("already with the line endings of Windows", has_no_ending)
}

fn invented() -> impl Strategy<Value = Invented> {
    let kind = prop_oneof![
        Just(PartKind::Same),
        Just(PartKind::Removed),
        Just(PartKind::Added)
    ];
    let line = (kind, prop::sample::select(WORDS.to_vec()));
    let lines = prop::collection::vec(line, 1..14);
    (lines, any::<bool>(), any::<[bool; 2]>()).prop_map(|(lines, is_windows, ends)| {
        let ending: &[u8] = if is_windows { b"\r" } else { b"" };
        let lines = lines.into_iter();
        let lines: Vec<_> = lines
            .map(|(kind, word)| (kind, [word, ending].concat()))
            .collect();
        // Se l'ultima riga è la stessa nelle due versioni, anche la fine lo è.
        let is_last_shared = lines
            .last()
            .is_some_and(|(kind, _)| *kind == PartKind::Same);
        Invented {
            old_ends_with_newline: if is_last_shared { ends[1] } else { ends[0] },
            new_ends_with_newline: ends[1],
            lines,
        }
    })
}

/// Numeri di tutte le righe cambiate.
fn changes(patch: &[PatchLine<'_>]) -> ChosenLines {
    let number = |other: PartKind, wanted: PartKind| -> BTreeSet<usize> {
        let version = patch.iter().filter(|line| line.kind != other);
        let numbered = (1..).zip(version);
        let chosen = numbered.filter(|(_, line)| line.kind == wanted);
        chosen.map(|(number, _)| number).collect()
    };
    ChosenLines {
        removed: number(PartKind::Added, PartKind::Removed),
        added: number(PartKind::Removed, PartKind::Added),
    }
}

/// Tiene un numero sì e uno no secondo `mask`.
fn some_of(numbers: &BTreeSet<usize>, mask: u32) -> BTreeSet<usize> {
    let numbers = numbers.iter().enumerate();
    let kept = numbers.filter(|(index, _)| mask >> (index % 32) & 1 == 1);
    kept.map(|(_, number)| *number).collect()
}

proptest! {
    /// Con tutte le righe si passa da una versione all'altra, byte per byte.
    #[test]
    fn choosing_everything_gives_the_other_version(invented in invented()) {
        let patch = invented.patch();
        let all = changes(&patch);
        // Senza righe cambiate non c'è nulla da scegliere.
        let Some(selection) = Selection::find(&patch, &all) else {
            return Ok(());
        };
        prop_assert!(selection.is_everything());
        let (old, new) = (invented.version(PartKind::Added), invented.version(PartKind::Removed));
        prop_assert_eq!(selection.applied(), new.clone());
        prop_assert_eq!(selection.reverted(), old.clone());
        prop_assert_eq!(selection.reverted_in_file(&new), Some(old));
    }

    /// Applicare delle righe alla versione di prima equivale a togliere le altre da quella nuova.
    #[test]
    fn chosen_lines_and_the_others_complete_each_other(
        invented in invented(),
        masks in any::<[u32; 2]>(),
    ) {
        let patch = invented.patch();
        let all = changes(&patch);
        let chosen = ChosenLines {
            removed: some_of(&all.removed, masks[0]),
            added: some_of(&all.added, masks[1]),
        };
        let others = ChosenLines {
            removed: all.removed.difference(&chosen.removed).copied().collect(),
            added: all.added.difference(&chosen.added).copied().collect(),
        };
        let pair = Selection::find(&patch, &chosen).zip(Selection::find(&patch, &others));
        let Some((chosen, others)) = pair else {
            return Ok(());
        };
        prop_assert_eq!(chosen.applied(), others.reverted());
        let new = invented.version(PartKind::Removed);
        prop_assert_eq!(chosen.reverted_in_file(&new), Some(others.applied()));
    }

    /// Un file con i fine riga di Windows, che git ha convertito prima di confrontarlo.
    #[test]
    fn line_endings_on_disk_are_kept(invented in converted(), masks in any::<[u32; 2]>()) {
        let patch = invented.patch();
        // Se non resta nessuna riga che va a capo, non si può sapere come lo facesse il file.
        let mut kept = patch.iter().filter(|line| line.kind != PartKind::Removed);
        let is_known = kept.any(|line| line.ends_with_newline);
        let all = changes(&patch);
        let chosen = ChosenLines {
            removed: some_of(&all.removed, masks[0]),
            added: some_of(&all.added, masks[1]),
        };
        let Some(selection) = Selection::find(&patch, &chosen).filter(|_| is_known) else {
            return Ok(());
        };
        let to_windows = |content: Vec<u8>| -> Vec<u8> {
            let bytes = content.into_iter();
            bytes.flat_map(|byte| if byte == b'\n' { vec![b'\r', b'\n'] } else { vec![byte] }).collect()
        };
        let on_disk = to_windows(invented.version(PartKind::Removed));
        let expected = to_windows(selection.reverted());
        prop_assert_eq!(selection.reverted_in_file(&on_disk), Some(expected));
    }
}

fn line(kind: PartKind, text: &str) -> PatchLine<'_> {
    PatchLine {
        kind,
        text: text.as_bytes(),
        ends_with_newline: true,
    }
}

fn chosen(removed: &[usize], added: &[usize]) -> ChosenLines {
    ChosenLines {
        removed: removed.iter().copied().collect(),
        added: added.iter().copied().collect(),
    }
}

#[test]
fn numbers_that_are_not_changes_are_refused() {
    let patch = [
        line(PartKind::Same, "a"),
        line(PartKind::Removed, "b"),
        line(PartKind::Added, "c"),
    ];
    for wrong in [
        chosen(&[], &[]),
        chosen(&[1], &[]),
        chosen(&[], &[1]),
        chosen(&[2, 9], &[]),
    ] {
        assert!(Selection::find(&patch, &wrong).is_none(), "{wrong:?}");
    }
    let only_added = Selection::find(&patch, &chosen(&[], &[2])).unwrap();
    assert!(!only_added.is_everything());
    assert_eq!(only_added.applied(), b"a\nb\nc\n");
    assert_eq!(only_added.reverted(), b"a\n");
}

/// Un filtro può cambiare tutto il contenuto: le righe del disco non sono quelle confrontate.
#[test]
fn a_file_converted_in_other_ways_is_left_alone() {
    let patch = [line(PartKind::Same, "A"), line(PartKind::Added, "B")];
    let selection = Selection::find(&patch, &chosen(&[], &[2])).unwrap();
    for on_disk in ["a\nb\n", "A\n", "A\nB\nC\n", "A\nB"] {
        assert_eq!(selection.reverted_in_file(on_disk.as_bytes()), None);
    }
    let kept = selection.reverted_in_file(b"A\r\nB\n").unwrap();
    assert_eq!(kept, b"A\r\n");
}
