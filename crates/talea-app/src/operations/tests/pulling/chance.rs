//! Scelte a caso che si possono ripetere, e come si risolve un conflitto senza perdere nulla.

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
    let mut is_base = false;
    let mut kept = String::new();
    for line in text.lines() {
        if ["<<<<<<<", "=======", ">>>>>>>"]
            .iter()
            .any(|mark| line.starts_with(mark))
        {
            is_base = false;
        } else if line.starts_with("|||||||") {
            is_base = true;
        } else if !is_base {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    kept
}
