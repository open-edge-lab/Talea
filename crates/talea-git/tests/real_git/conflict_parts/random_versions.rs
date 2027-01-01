//! Versioni a caso: divise in parti e rimesse insieme devono tornare quelle, e scegliendone sempre una deve uscirne ciò
//! che ne uscirebbe da git.

use talea_core::{ConflictContent, ConflictPart, ConflictSide, RepositoryPath};
use talea_git::read_conflict_content;
use talea_testkit::TestRepository;

use super::super::Workshop;
use super::put_in_conflict;

/// Numeri a caso sempre uguali, per poter ripetere una prova fallita.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, count: u64) -> u64 {
        // xorshift
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % count
    }

    /// Poche parole, che si ripetono: così ci sono più modi di farle corrispondere.
    fn line(&mut self) -> String {
        const WORDS: [&str; 9] = [
            "{\n",
            "}\n",
            "\n",
            "a\n",
            "b\n",
            "c\n",
            "d\n",
            "e\r\n",
            "@@ -1 +1 @@\n",
        ];
        let index = usize::try_from(self.roll(WORDS.len() as u64)).unwrap();
        WORDS[index].to_owned()
    }

    fn text(&mut self) -> Vec<String> {
        (0..self.roll(24)).map(|_| self.line()).collect()
    }

    /// Lo stesso testo con qualche riga tolta, aggiunta o cambiata.
    fn edited(&mut self, text: &[String]) -> Vec<String> {
        let mut edited = Vec::new();
        for line in text {
            match self.roll(12) {
                0 => {}
                1 => edited.push(self.line()),
                2 => edited.extend([line.clone(), self.line()]),
                3 => edited.extend([self.line(), line.clone()]),
                _ => edited.push(line.clone()),
            }
        }
        if self.roll(8) == 0 {
            edited.push("no newline".to_owned());
        }
        edited
    }
}

/// Il file, come lo vede una delle due parti o scegliendo sempre la stessa.
fn assemble(parts: &[ConflictPart], side: ConflictSide, is_result: bool) -> String {
    let lines = parts.iter().flat_map(|part| match part {
        ConflictPart::Same { lines } => lines,
        ConflictPart::Joined { from, lines, other } => {
            if is_result || *from == side {
                lines
            } else {
                other
            }
        }
        ConflictPart::Clash { ours, theirs, .. } => match side {
            ConflictSide::Ours => ours,
            ConflictSide::Theirs => theirs,
        },
    });
    lines.map(String::as_str).collect()
}

/// Falso per le versioni di git che non sanno unire un file solo come fanno con un commit.
fn merges_files_alike(test: &TestRepository) -> bool {
    let version = test.git(&["--version"]);
    let version = version.trim_start_matches("git version ");
    let mut numbers = version
        .split('.')
        .map(|number| number.parse::<u32>().unwrap_or(0));
    (numbers.next(), numbers.next()) >= (Some(2), Some(44))
}

/// Che cosa ne farebbe git, scegliendo sempre la stessa parte dove si scontrano.
fn merged_by_git(test: &TestRepository, versions: &[String; 3], side: ConflictSide) -> String {
    let [base, ours, theirs] = versions;
    for (name, content) in [("base", base), ("ours", ours), ("theirs", theirs)] {
        std::fs::write(test.parent().join(name), content).unwrap();
    }
    let option = match side {
        ConflictSide::Ours => "--ours",
        ConflictSide::Theirs => "--theirs",
    };
    let fixed = [
        "merge-file",
        "--quiet",
        "--diff-algorithm=histogram",
        option,
    ];
    test.git(&[&fixed[..], &["../ours", "../base", "../theirs"]].concat());
    std::fs::read_to_string(test.parent().join("ours")).unwrap()
}

/// Ciò che git scrive nella cartella si riconosce, e si nota anche una sola riga aggiunta dall'utente.
async fn is_known_who_wrote(
    workshop: &Workshop,
    path: &RepositoryPath,
    parts: &[ConflictPart],
    context: &str,
) {
    let Workshop { test, git, layout } = workshop;
    let is_written_by_hand = async || {
        let read = read_conflict_content(git.reader(), layout, path).await;
        let ConflictContent::Text {
            is_written_by_hand, ..
        } = read.expect(context)
        else {
            panic!("not text, {context}");
        };
        is_written_by_hand
    };
    test.git(&["checkout", "--quiet", "--merge", "--", path.as_str()]);
    let shown = test.read(path.as_str()).unwrap();
    // Riaprendo un conflitto git cerca le righe in comune in un altro modo. Se così non trova più nessuno scontro, sembra
    // che lo abbia risolto l'utente: è l'unico caso in cui si può sbagliare.
    let is_shown = shown.windows(7).any(|bytes| bytes == b"<<<<<<<");
    let is_seen = parts
        .iter()
        .any(|part| matches!(part, ConflictPart::Clash { .. }));
    if is_shown || !is_seen {
        assert!(!is_written_by_hand().await, "git wrote it, {context}");
    }
    let file = test.work_tree().join(path.as_str());
    std::fs::write(file, [&shown[..], b"mine\n"].concat()).unwrap();
    assert!(is_written_by_hand().await, "one more line, {context}");
}

async fn try_random_versions(seed: u64, rounds: usize) {
    let test = TestRepository::with_commit();
    let can_compare = merges_files_alike(&test);
    let workshop = Workshop::new(test).await;
    let Workshop { test, git, layout } = &workshop;
    let mut dice = Dice(seed);
    for round in 0..rounds {
        let base = dice.text();
        let versions = [base.clone(), dice.edited(&base), dice.edited(&base)];
        let versions = versions.map(|lines| lines.concat());
        // Di uno su cinque non si sa com'era prima.
        let is_added = dice.roll(5) == 0;
        let [base, ours, theirs] = &versions;
        let base = (!is_added).then_some(base.as_bytes());
        let path = format!("{round}.txt");
        put_in_conflict(
            test,
            &path,
            [base, Some(ours.as_bytes()), Some(theirs.as_bytes())],
        );
        let path = RepositoryPath::parse(&path).unwrap();
        let read = read_conflict_content(git.reader(), layout, &path).await;
        let context = format!("seed {seed}, round {round}: {versions:?}, added: {is_added}");
        let ConflictContent::Text { parts, .. } = read.expect(&context) else {
            panic!("not text, {context}");
        };
        assert_eq!(
            assemble(&parts, ConflictSide::Ours, false),
            *ours,
            "{context}"
        );
        assert_eq!(
            assemble(&parts, ConflictSide::Theirs, false),
            *theirs,
            "{context}"
        );
        for part in &parts {
            if let ConflictPart::Clash { ours, theirs, .. } = part {
                assert_ne!(ours, theirs, "nothing to choose, {context}");
            }
        }
        if round % 4 == 0 {
            is_known_who_wrote(&workshop, &path, &parts, &context).await;
        }
        if can_compare && !is_added {
            for side in [ConflictSide::Ours, ConflictSide::Theirs] {
                let chosen = assemble(&parts, side, true);
                let expected = merged_by_git(test, &versions, side);
                assert_eq!(chosen, expected, "{side:?}, {context}");
            }
        }
    }
}

#[tokio::test]
async fn random_versions_are_split_like_git() {
    let tries = [7, 11, 13, 17].map(|seed| try_random_versions(seed, 12));
    futures_util::future::join_all(tries).await;
}

#[tokio::test]
#[ignore = "thousands of versions take minutes: before a release"]
async fn many_random_versions_are_split_like_git() {
    let start = std::env::var("FROM").map_or(1000, |number| number.parse().unwrap());
    let tries = (start..start + 8).map(|seed| try_random_versions(seed, 150));
    futures_util::future::join_all(tries).await;
}
