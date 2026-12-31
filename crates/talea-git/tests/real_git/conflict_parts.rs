//! Un file in conflitto diviso in parti: chi ha cambiato che cosa, e che cosa si trova nella cartella.

mod random_versions;

use talea_core::{
    ConflictContent, ConflictPart, ConflictSide, LineEnding, RepositoryPath, TextEncoding,
    WholeReason,
};
use talea_git::{GitError, read_conflict_content};
use talea_testkit::TestRepository;

use super::Workshop;

const NAME: &str = "file.txt";

/// Mette nello stage queste versioni di un file, come farebbe un'unione: quella di partenza, la nostra e la loro.
fn put_in_conflict(test: &TestRepository, path: &str, versions: [Option<&[u8]>; 3]) {
    let known = (1..)
        .zip(versions)
        .filter_map(|(stage, content)| Some((stage, content?)));
    let entries = known.map(|(stage, content): (u8, _)| {
        let file = test.parent().join("version");
        std::fs::write(&file, content).unwrap();
        let file = file.to_str().unwrap();
        let object = test.git(&["hash-object", "-w", "--no-filters", file]);
        format!("100644 {object} {stage}\t{path}\n")
    });
    let entries = entries.collect::<Vec<_>>().concat();
    test.git_reading(&["update-index", "--index-info"], &entries);
}

struct Clash {
    workshop: Workshop,
}

impl Clash {
    async fn of(versions: [Option<&[u8]>; 3]) -> Self {
        let test = TestRepository::with_commit();
        put_in_conflict(&test, NAME, versions);
        let workshop = Workshop::new(test).await;
        Self { workshop }
    }

    async fn read(&self) -> Result<ConflictContent, GitError> {
        let Workshop { git, layout, .. } = &self.workshop;
        let path = RepositoryPath::parse(NAME).unwrap();
        read_conflict_content(git.reader(), layout, &path).await
    }

    async fn parts(&self) -> Vec<ConflictPart> {
        match self.read().await.unwrap() {
            ConflictContent::Text { parts, .. } => parts,
            whole @ ConflictContent::Whole { .. } => panic!("{whole:?} is not text"),
        }
    }

    /// Vero se avverte che nel file c'è qualcosa di scritto a mano.
    async fn is_written_by_hand(&self) -> bool {
        match self.read().await.unwrap() {
            ConflictContent::Text {
                is_written_by_hand, ..
            } => is_written_by_hand,
            whole @ ConflictContent::Whole { .. } => panic!("{whole:?} is not text"),
        }
    }
}

fn lines(text: &str) -> Vec<String> {
    text.split_inclusive('\n').map(str::to_owned).collect()
}

fn same(text: &str) -> ConflictPart {
    ConflictPart::Same { lines: lines(text) }
}

fn joined(from: ConflictSide, text: &str, other: &str) -> ConflictPart {
    ConflictPart::Joined {
        from,
        lines: lines(text),
        other: lines(other),
    }
}

fn clash(ours: &str, theirs: &str, base: Option<&str>) -> ConflictPart {
    ConflictPart::Clash {
        ours: lines(ours),
        theirs: lines(theirs),
        base: base.map(lines),
    }
}

#[tokio::test]
async fn parts_tell_who_changed_what() {
    let base = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
    let ours = "1\nOURS\n3\n4\n5\n6\n7\nours 8\n9\nboth\n";
    let theirs = "1\n2\n3\n5\n6\n7\ntheirs 8\ntheirs too\n9\nboth\n";
    let versions = [base, ours, theirs].map(|text| Some(text.as_bytes()));
    let expected = [
        same("1\n"),
        joined(ConflictSide::Ours, "OURS\n", "2\n"),
        same("3\n"),
        joined(ConflictSide::Theirs, "", "4\n"),
        same("5\n6\n7\n"),
        clash("ours 8\n", "theirs 8\ntheirs too\n", Some("8\n")),
        // Aggiunta uguale da tutte e due: non c'è nulla da scegliere.
        same("9\nboth\n"),
    ];
    assert_eq!(Clash::of(versions).await.parts().await, expected);
}

/// Dentro uno scontro, ciò che hanno scritto uguale non si sceglie. Tre righe in mezzo però non bastano a dividerlo.
#[tokio::test]
async fn equal_lines_inside_a_clash_are_not_a_choice() {
    let of = async |base: Option<&str>, ours: &str, theirs: &str| {
        let versions = [base, Some(ours), Some(theirs)];
        let versions = versions.map(|text| text.map(str::as_bytes));
        Clash::of(versions).await.parts().await
    };
    assert_eq!(
        of(Some("old\n"), "a\nx\nz\n", "a\ny\nz\n").await,
        [same("a\n"), clash("x\n", "y\n", Some("old\n")), same("z\n")],
    );
    // Aggiunto da tutte e due.
    assert_eq!(
        of(None, "a\nb\nc\nx\nd\n", "a\nb\nc\nd\n").await,
        [same("a\nb\nc\n"), clash("x\n", "", None), same("d\n")],
    );
    assert_eq!(
        of(None, "x\n1\n2\n3\ny\n", "X\n1\n2\n3\nY\n").await,
        [clash("x\n1\n2\n3\ny\n", "X\n1\n2\n3\nY\n", None)],
    );
    assert_eq!(
        of(Some("old\n"), "x\n1\n2\n3\n4\ny\n", "X\n1\n2\n3\n4\nY\n").await,
        [
            clash("x\n", "X\n", None),
            same("1\n2\n3\n4\n"),
            clash("y\n", "Y\n", None),
        ],
    );
}

#[tokio::test]
async fn line_endings_and_old_encodings_are_kept() {
    let windows = [
        Some(&b"a\r\nb\r\n"[..]),
        Some(b"a\r\nours"),
        Some(b"a\r\nb\r\nend\r\n"),
    ];
    let read = Clash::of(windows).await.read().await.unwrap();
    let ConflictContent::Text {
        parts, line_ending, ..
    } = read
    else {
        panic!("{read:?} is not text");
    };
    assert_eq!(line_ending, LineEnding::Lf, "one line of two is not enough");
    let expected = [same("a\r\n"), clash("ours", "b\r\nend\r\n", Some("b\r\n"))];
    assert_eq!(parts, expected);

    let old = [
        Some(&b"perch\xe9\n"[..]),
        Some(b"perch\xe9 no\n"),
        Some(b"perch\xe9 s\xec\n"),
    ];
    let read = Clash::of(old).await.read().await.unwrap();
    let ConflictContent::Text {
        parts, encoding, ..
    } = read
    else {
        panic!("{read:?} is not text");
    };
    assert_eq!(encoding, TextEncoding::Windows1252);
    let expected = clash("perché no\n", "perché sì\n", Some("perché\n"));
    assert_eq!(parts, [expected]);
}

#[tokio::test]
async fn some_files_are_chosen_whole() {
    let small = Some(&b"a\n"[..]);
    let pointer = &b"version https://git-lfs.github.com/spec/v1\noid sha256:1\nsize 1\n"[..];
    let large = "a line of text\n".repeat(400_000);
    let cases = [
        ([small, small, None], WholeReason::Removed),
        ([small, None, small], WholeReason::Removed),
        ([small, Some(b"\0"), small], WholeReason::Binary),
        ([None, Some(pointer), small], WholeReason::Pointer),
        (
            [small, Some(large.as_bytes()), small],
            WholeReason::TooLarge,
        ),
    ];
    for (versions, reason) in cases {
        let clash = Clash::of(versions).await;
        let whole = ConflictContent::Whole { reason };
        assert_eq!(clash.read().await.unwrap(), whole);
    }
    let clash = Clash::of([small, Some(b"b\n"), Some(b"c\n")]).await;
    let test = &clash.workshop.test;
    test.write(".gitattributes", "*.txt -merge\n");
    let kept_whole = ConflictContent::Whole {
        reason: WholeReason::KeptWhole,
    };
    assert_eq!(clash.read().await.unwrap(), kept_whole);
}

/// La pagina ne disegnerebbe migliaia, e nessuno li sceglierebbe uno per uno.
#[tokio::test]
async fn a_file_in_too_many_pieces_is_chosen_whole() {
    // Fra uno scontro e l'altro ci sono abbastanza righe uguali perché restino separati.
    let version = |who: &str, clashes: usize| {
        let piece = |number| format!("{who} {number}\n1\n2\n3\n4\n");
        (0..clashes).map(piece).collect::<String>().into_bytes()
    };
    for (clashes, is_whole) in [(1_900, false), (2_100, true)] {
        let [base, ours, theirs] = ["base", "ours", "theirs"].map(|who| version(who, clashes));
        let file = Clash::of([Some(&base), Some(&ours), Some(&theirs)]).await;
        let content = file.read().await.unwrap();
        let expected = ConflictContent::Whole {
            reason: WholeReason::TooLarge,
        };
        assert_eq!(content == expected, is_whole, "{clashes}");
    }
}

#[tokio::test]
async fn a_file_that_is_not_in_conflict_has_no_parts() {
    let workshop = Workshop::new(TestRepository::with_commit()).await;
    let path = RepositoryPath::parse("README.md").unwrap();
    let read = read_conflict_content(workshop.git.reader(), &workshop.layout, &path).await;
    assert!(matches!(read, Err(GitError::Outdated { .. })), "{read:?}");
}

/// Ciò che ha scritto l'utente si riconosce da ciò che ci ha messo git, comunque sia arrivato il conflitto.
#[tokio::test]
async fn what_the_user_wrote_is_told_apart() {
    let test = TestRepository::with_commit();
    test.git(&["config", "core.autocrlf", "true"]);
    test.git(&["config", "core.safecrlf", "false"]);
    let content = |middle: &str, end: &str| format!("1\n2\n{middle}\n4\n5\n6\n{end}\n");
    test.write(NAME, &content("3", "7"));
    test.commit("Base");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write(NAME, &content("topic", "7"));
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write(NAME, &content("main", "main 7"));
    test.commit("Main");
    for style in ["merge", "diff3"] {
        test.git(&["config", "merge.conflictStyle", style]);
        test.git(&["reset", "--quiet", "--hard"]);
        test.git_expecting_failure(&["merge", "topic"]);
        let clash = Clash {
            workshop: Workshop::new(test.duplicate()).await,
        };
        let test = &clash.workshop.test;
        assert!(
            !clash.is_written_by_hand().await,
            "{style}, as git wrote it"
        );
        let shown = test.read(NAME).unwrap();
        std::fs::write(
            test.work_tree().join(NAME),
            [&shown[..], b"mine\n"].concat(),
        )
        .unwrap();
        assert!(clash.is_written_by_hand().await, "{style}, with my line");
        for known in [content("main", "main 7"), content("topic", "main 7")] {
            test.write(NAME, &known);
            assert!(!clash.is_written_by_hand().await, "{style}, {known}");
        }
        std::fs::remove_file(test.work_tree().join(NAME)).unwrap();
        assert!(!clash.is_written_by_hand().await, "{style}, no file");
    }
}
