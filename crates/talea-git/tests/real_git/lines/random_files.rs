//! File a caso, confrontati con ciò che git farebbe con il file intero.

use talea_core::ChosenLines;
use talea_testkit::TestRepository;

use super::Lines;

/// Numeri a caso sempre uguali, per poter ripetere una prova fallita.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        // xorshift
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn pick<'a>(&mut self, values: &[&'a [u8]]) -> &'a [u8] {
        let count = u64::try_from(values.len()).unwrap();
        values[usize::try_from(self.roll() % count).unwrap()]
    }

    fn file(&mut self, newlines: &[&[u8]]) -> Vec<u8> {
        const WORDS: [&[u8]; 6] = [b"a", b"b", b"", b"-- x", b"\xe8", "però 🌱".as_bytes()];
        let mut content = Vec::new();
        for _ in 0..=self.roll() % 9 {
            content.extend(self.pick(&WORDS));
            content.extend(self.pick(newlines));
        }
        content.extend(self.pick(&[b"last", b""]));
        content
    }
}

/// Un po' di righe e poi le altre: alla fine deve essere come con il file intero.
async fn try_random_files(seed: u64, newlines: &[&[u8]], autocrlf: &str) {
    let test = TestRepository::with_commit();
    test.git(&["config", "core.autocrlf", autocrlf]);
    test.git(&["config", "core.safecrlf", "false"]);
    let lines = Lines::new(test, "file.txt").await;
    let test = &lines.workshop.test;
    let write = |content: &[u8]| std::fs::write(test.work_tree().join("file.txt"), content);
    let mut dice = Dice(seed);
    for round in 0..8 {
        write(&dice.file(newlines)).unwrap();
        test.git(&["add", "file.txt"]);
        let old = lines.index();
        let new_content = dice.file(newlines);
        write(&new_content).unwrap();
        let Some(all) = lines.unstaged().await else {
            continue;
        };
        let context = format!("seed {seed}, round {round}, {all:?}", all = all.lines);
        let some = all.some(dice.roll());
        if some.lines != ChosenLines::default() {
            lines.stage(&some).await.expect(&context);
            assert_eq!(lines.content(), new_content, "{context}");
        }
        if let Some(rest) = lines.unstaged().await {
            lines.stage(&rest).await.expect(&context);
        }
        let staged = lines.index();
        test.git(&["add", "--renormalize", "file.txt"]);
        assert_eq!(staged, lines.index(), "{context}");

        // Ora il contrario: si torna alla versione di prima scartando in due volte.
        let mode_and_object = old.split_whitespace().take(2).collect::<Vec<_>>();
        let entry = format!("{},{},file.txt", mode_and_object[0], mode_and_object[1]);
        test.git(&["update-index", "--cacheinfo", &entry]);
        let some = lines.unstaged().await.unwrap().some(dice.roll());
        if some.lines != ChosenLines::default() {
            lines.discard(&some).await.expect(&context);
        }
        if let Some(rest) = lines.unstaged().await {
            lines.discard(&rest).await.expect(&context);
        }
        assert!(lines.unstaged().await.is_none(), "{context}");
        assert_eq!(lines.index(), old, "{context}");
    }
}

#[tokio::test]
async fn random_files_are_staged_and_discarded_exactly() {
    try_random_files(7, &[b"\n"], "false").await;
}

#[tokio::test]
async fn random_files_with_windows_line_endings_are_exact() {
    try_random_files(11, &[b"\r\n"], "false").await;
}

#[tokio::test]
async fn random_files_with_mixed_line_endings_are_exact() {
    try_random_files(13, &[b"\r\n", b"\n"], "false").await;
}

/// Git converte i fine riga: nello stage sono di un tipo, sul disco di un altro.
#[tokio::test]
async fn random_files_with_converted_line_endings_are_exact() {
    try_random_files(17, &[b"\r\n"], "true").await;
}
