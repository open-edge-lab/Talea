//! Scelte a caso che si possono ripetere, e come si risolve un conflitto senza perdere nulla.

use serde_json::json;
use talea_core::ErrorCode;

use crate::operations::tests::bench::Bench;

/// Numeri a caso, ma sempre gli stessi partendo dallo stesso seme.
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, sides: usize) -> usize {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let sides = u64::try_from(sides).unwrap();
        usize::try_from((mixed ^ (mixed >> 31)) % sides).unwrap()
    }

    pub fn is_lucky(&mut self, percent: usize) -> bool {
        self.roll(100) < percent
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        (!items.is_empty()).then(|| items[self.roll(items.len())])
    }
}

/// Un conflitto risolto tenendo le righe di tutti e due.
pub fn both_versions(text: &str) -> String {
    versions(text, |_| true)
}

/// Se nel frattempo l'utente ha scritto in un file in conflitto, lo unisce lì a mano: scegliendo o componendo sparirebbe
/// ciò che ha scritto. Falso se non ci ha scritto nulla.
pub async fn joined_by_hand(bench: &Bench, name: &str) -> Result<bool, ErrorCode> {
    let text = bench.text(name).unwrap_or_default();
    if !text.contains("MINE-MEANWHILE") {
        return Ok(false);
    }
    bench.test.write(name, &both_versions(&text));
    let resolved = bench.try_call("conflict.resolve", json!({ "path": name }));
    resolved.await.map(|_| true)
}

/// Un conflitto risolto tenendo una versione sola dove si scontrano, e tutto il resto.
pub fn one_version(text: &str, is_ours: bool) -> String {
    let wanted = if is_ours { Part::Ours } else { Part::Theirs };
    versions(text, |part| part == wanted)
}

/// Dove si trova una riga, fra i segni di un conflitto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Ours,
    Base,
    Theirs,
}

fn versions(text: &str, is_kept: impl Fn(Part) -> bool) -> String {
    let marks = [
        ("<<<<<<<", Some(Part::Ours)),
        ("|||||||", Some(Part::Base)),
        ("=======", Some(Part::Theirs)),
        (">>>>>>>", None),
    ];
    let mut part = None;
    let mut kept = String::new();
    for line in text.lines() {
        if let Some((_, next)) = marks.iter().find(|(mark, _)| line.starts_with(mark)) {
            part = *next;
        } else if part.is_none_or(|part| part != Part::Base && is_kept(part)) {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    kept
}
