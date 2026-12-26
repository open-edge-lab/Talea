//! Stage e scarto di singole righe, confrontati con ciò che git farebbe con il file intero.

use std::collections::BTreeSet;

use talea_core::{ChosenLines, DifferenceVersion, FileDifference, PartKind, RepositoryPath};
use talea_git::{
    ComparedFile, GitError, LineChoice, LineDiscard, read_line_discard, read_staged_difference,
    read_unstaged_difference, read_untracked_file, stage_lines, unstage_lines, write_work_file,
};
use talea_testkit::TestRepository;

use super::Workshop;

/// Righe cambiate e versione della differenza, come le conosce l'interfaccia.
struct Seen {
    lines: ChosenLines,
    version: DifferenceVersion,
}

impl Seen {
    fn of(difference: FileDifference) -> Option<Self> {
        let FileDifference::Text { parts, version, .. } = difference else {
            return None;
        };
        let (mut before, mut after) = (0, 0);
        let mut lines = ChosenLines::default();
        for part in parts {
            for _ in part.lines {
                before += usize::from(part.kind != PartKind::Added);
                after += usize::from(part.kind != PartKind::Removed);
                match part.kind {
                    PartKind::Same => {}
                    PartKind::Removed => drop(lines.removed.insert(before)),
                    PartKind::Added => drop(lines.added.insert(after)),
                }
            }
        }
        let version = version.expect("local differences have a version");
        Some(Self { lines, version })
    }

    /// Tiene le righe la cui posizione corrisponde a un bit acceso.
    fn some(mut self, mask: u64) -> Self {
        let keep = |numbers: &BTreeSet<usize>, offset: usize| {
            let numbers = numbers.iter().enumerate();
            let kept = numbers.filter(|(index, _)| mask >> ((index + offset) % 64) & 1 == 1);
            kept.map(|(_, number)| *number).collect()
        };
        let offset = self.lines.removed.len();
        self.lines = ChosenLines {
            removed: keep(&self.lines.removed, 0),
            added: keep(&self.lines.added, offset),
        };
        self
    }
}

struct Lines {
    workshop: Workshop,
    path: RepositoryPath,
}

impl Lines {
    async fn new(test: TestRepository, path: &str) -> Self {
        Self {
            workshop: Workshop::new(test).await,
            path: RepositoryPath::parse(path).unwrap(),
        }
    }

    fn file(&self) -> ComparedFile<'_> {
        ComparedFile {
            path: &self.path,
            previous_path: None,
        }
    }

    async fn unstaged(&self) -> Option<Seen> {
        let Workshop { git, layout, .. } = &self.workshop;
        let read = read_unstaged_difference(git.reader(), layout, &self.path);
        Seen::of(read.await.unwrap())
    }

    async fn staged(&self) -> Option<Seen> {
        let Workshop { git, layout, .. } = &self.workshop;
        Seen::of(
            read_staged_difference(git.reader(), layout, self.file())
                .await
                .unwrap(),
        )
    }

    async fn untracked(&self) -> Seen {
        let read = read_untracked_file(&self.workshop.layout, &self.path);
        Seen::of(read.await.unwrap()).unwrap()
    }

    fn choice<'a>(&'a self, seen: &'a Seen) -> LineChoice<'a> {
        LineChoice {
            file: self.file(),
            lines: &seen.lines,
            version: &seen.version,
        }
    }

    async fn stage(&self, seen: &Seen) -> Result<(), GitError> {
        let Workshop { git, layout, .. } = &self.workshop;
        stage_lines(git, layout, self.choice(seen)).await
    }

    async fn unstage(&self, seen: &Seen) -> Result<(), GitError> {
        let Workshop { git, layout, .. } = &self.workshop;
        unstage_lines(git, layout, self.choice(seen)).await
    }

    async fn discard(&self, seen: &Seen) -> Result<LineDiscard, GitError> {
        let Workshop { git, layout, .. } = &self.workshop;
        let discard = read_line_discard(git, layout, self.choice(seen)).await?;
        if let LineDiscard::Rewrite(content) = &discard {
            write_work_file(layout, &self.path, content)?;
        }
        Ok(discard)
    }

    /// Contenuto e tipo del file in stage.
    fn index(&self) -> String {
        let arguments = ["ls-files", "--stage", "--", self.path.as_str()];
        self.workshop.test.git(&arguments)
    }

    fn content(&self) -> Vec<u8> {
        self.workshop.test.read(self.path.as_str()).unwrap()
    }
}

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

#[tokio::test]
async fn lines_are_unstaged_exactly() {
    let test = TestRepository::with_commit();
    test.write("file.txt", "a\nb\nc\n");
    test.commit("Second");
    test.write("file.txt", "a\nB\nc\nd\n");
    test.git(&["add", "--all"]);
    let lines = Lines::new(test, "file.txt").await;

    let mut seen = lines.staged().await.unwrap();
    seen.lines = ChosenLines {
        removed: [2].into(),
        added: [2].into(),
    };
    lines.unstage(&seen).await.unwrap();
    let staged = lines.workshop.test.git(&["show", ":file.txt"]);
    assert_eq!(staged, "a\nb\nc\nd");
    assert_eq!(lines.content(), b"a\nB\nc\nd\n");

    // La differenza è cambiata: gli stessi numeri ora indicherebbero altro.
    let refused = lines.unstage(&seen).await;
    assert!(matches!(refused, Err(GitError::Outdated { .. })));
}

#[tokio::test]
async fn a_new_file_can_be_staged_in_part() {
    let test = TestRepository::with_commit();
    test.write("new.txt", "a\nb\nc\n");
    let lines = Lines::new(test, "new.txt").await;
    let mut seen = lines.untracked().await;
    let all = seen.lines.clone();
    seen.lines.added = [2].into();

    lines.stage(&seen).await.unwrap();

    let test = &lines.workshop.test;
    assert_eq!(test.git(&["show", ":new.txt"]), "b");
    assert_eq!(test.git(&["status", "--porcelain"]), "AM new.txt");
    // Tolte tutte le sue righe, git non lo conosce più.
    let staged = lines.staged().await.unwrap();
    lines.unstage(&staged).await.unwrap();
    assert_eq!(test.git(&["status", "--porcelain"]), "?? new.txt");

    let whole = Seen { lines: all, ..seen };
    assert_eq!(lines.discard(&whole).await.unwrap(), LineDiscard::WholeFile);
}

#[tokio::test]
async fn a_deleted_file_comes_back_in_part_or_goes_away_whole() {
    let test = TestRepository::with_commit();
    test.write("gone.txt", "a\nb\nc\n");
    test.commit("Second");
    std::fs::remove_file(test.work_tree().join("gone.txt")).unwrap();
    let lines = Lines::new(test, "gone.txt").await;
    let test = &lines.workshop.test;

    let all = lines.unstaged().await.unwrap();
    lines.stage(&all).await.unwrap();
    assert_eq!(test.git(&["status", "--porcelain"]), "D  gone.txt");
    let staged = lines.staged().await.unwrap();
    lines.unstage(&staged).await.unwrap();
    assert_eq!(test.git(&["status", "--porcelain"]), " D gone.txt");

    let mut one = lines.unstaged().await.unwrap();
    one.lines.removed = [2].into();
    lines.discard(&one).await.unwrap();
    assert_eq!(lines.content(), b"b\n");
}

/// Un filtro che cambia l'ordine delle righe: quelle viste nel file non sono quelle registrate.
#[tokio::test]
async fn lines_converted_by_a_filter_are_refused() {
    let test = TestRepository::with_commit();
    test.git(&["config", "filter.sort.clean", "sort"]);
    test.write(".gitattributes", "*.txt filter=sort\n");
    test.write("known.txt", "a\nb\n");
    test.commit("Second");
    test.write("known.txt", "c\nb\na\n");
    test.write("new.txt", "2\n1\n");
    let status = test.git(&["status", "--porcelain"]);
    let new = Lines::new(test, "new.txt").await;

    let mut seen = new.untracked().await;
    seen.lines.added = [1].into();
    let refused = new.stage(&seen).await;
    assert!(
        matches!(refused, Err(GitError::LinesNotSelectable { .. })),
        "{refused:?}"
    );
    assert_eq!(new.workshop.test.git(&["status", "--porcelain"]), status);

    let known = Lines {
        path: RepositoryPath::parse("known.txt").unwrap(),
        ..new
    };
    let seen = known.unstaged().await.unwrap();
    let refused = known.discard(&seen).await;
    assert!(
        matches!(refused, Err(GitError::LinesNotSelectable { .. })),
        "{refused:?}"
    );
    // Lo stage invece riceve proprio ciò che la differenza mostra.
    known.stage(&seen).await.unwrap();
    let staged = known.workshop.test.git(&["show", ":known.txt"]);
    assert_eq!(staged, "a\nb\nc");
}
