//! Unioni calcolate prima di cominciarle: il risultato deve essere quello che scriverebbe git da solo.

use talea_core::{AnyBranch, CommitId, ReferenceName, RepositoryLayout};
use talea_git::{ChangingGit, Foresight, GitError, Rewrite, foresee_merge, merge};
use talea_testkit::TestRepository;

use super::{changing_git, head_of};

const LINES: &str = "a\nb\nc\nd\ne\nf\ng\nh\n";

/// Ciò che fa uno dei due branch.
type Work = fn(&TestRepository);

/// Partendo da alcuni file in due cartelle, che cosa cambia nell'altro branch e che cosa in questo.
const SHAPES: &[(&str, Work, Work)] = &[
    (
        "different files",
        |test| test.write("one/first.txt", "TOPIC\n"),
        |test| test.write("two/other.txt", "MAIN\n"),
    ),
    (
        "different lines",
        |test| test.write("one/first.txt", &LINES.replace('a', "TOPIC")),
        |test| test.write("one/first.txt", &LINES.replace('h', "MAIN")),
    ),
    (
        "the same line",
        |test| test.write("one/first.txt", &LINES.replace('a', "TOPIC")),
        |test| test.write("one/first.txt", &LINES.replace('a', "MAIN")),
    ),
    (
        "deleted there and changed here",
        |test| remove(test, "one/first.txt"),
        |test| test.write("one/first.txt", &LINES.replace('a', "MAIN")),
    ),
    (
        "changed there and deleted here",
        |test| test.write("one/first.txt", &LINES.replace('a', "TOPIC")),
        |test| remove(test, "one/first.txt"),
    ),
    (
        "added on both sides",
        |test| test.write("new.txt", "topic\n"),
        |test| test.write("new.txt", "main\n"),
    ),
    (
        "changed there and renamed here",
        |test| test.write("one/first.txt", &LINES.replace('a', "TOPIC")),
        |test| rename(test, "one/first.txt", "one/renamed.txt"),
    ),
    (
        "renamed twice",
        |test| rename(test, "one/first.txt", "one/topic.txt"),
        |test| rename(test, "one/first.txt", "one/main.txt"),
    ),
    (
        "a new file in a renamed folder",
        |test| test.write("one/new.txt", "topic\n"),
        |test| {
            for name in ["first.txt", "second.txt", "third.txt"] {
                rename(test, &format!("one/{name}"), &format!("moved/{name}"));
            }
        },
    ),
    (
        // Nessun file è in conflitto, ma git non sa in quale delle due va quello nuovo.
        "a new file in a folder split in two",
        |test| test.write("one/new.txt", "topic\n"),
        |test| {
            rename(test, "one/first.txt", "left/first.txt");
            rename(test, "one/second.txt", "right/second.txt");
            remove(test, "one/third.txt");
        },
    ),
    (
        "a folder there and a file here",
        |test| test.write("place/inside.txt", "topic\n"),
        |test| test.write("place", "main\n"),
    ),
    (
        "bytes that are not text",
        |test| write_bytes(test, "picture.bin", &[0, 159, 146, 150]),
        |test| write_bytes(test, "picture.bin", &[0, 1, 2, 3]),
    ),
    (
        "unusual names",
        |test| test.write("però 🌱/it's here.txt", "topic\n"),
        |test| test.write("però 🌱/it's here.txt", "main\n"),
    ),
];

fn remove(test: &TestRepository, name: &str) {
    std::fs::remove_file(test.work_tree().join(name)).unwrap();
}

fn rename(test: &TestRepository, from: &str, to: &str) {
    let content = test.read(from).unwrap();
    remove(test, from);
    write_bytes(test, to, &content);
}

fn write_bytes(test: &TestRepository, name: &str, content: &[u8]) {
    test.write(name, "");
    std::fs::write(test.work_tree().join(name), content).unwrap();
}

/// Lascia fare a git, che è il termine di paragone.
const LEFT_TO_GIT: Foresight = Foresight::LeftToGit {
    is_strategy_chosen: false,
    goes_back: false,
};

struct Merging {
    test: TestRepository,
    git: ChangingGit,
    layout: RepositoryLayout,
    branch: AnyBranch,
    commit: CommitId,
}

impl Merging {
    async fn new(theirs: Work, ours: Work) -> Self {
        let test = TestRepository::with_commit();
        for (index, name) in ["first", "second", "third"].iter().enumerate() {
            let lines = LINES.replace('b', &format!("{name} {index}"));
            test.write(&format!("one/{name}.txt"), &lines);
        }
        test.write("two/other.txt", LINES);
        test.commit("Base");
        test.git(&["switch", "--quiet", "--create", "topic"]);
        theirs(&test);
        test.commit("Theirs");
        test.git(&["switch", "--quiet", "main"]);
        ours(&test);
        test.commit("Ours");
        let name = ReferenceName::parse("topic").unwrap();
        let commit = CommitId::parse(&test.git(&["rev-parse", "topic"])).unwrap();
        let (git, layout) = changing_git(&test).await;
        Self {
            test,
            git,
            layout,
            branch: AnyBranch::Local { name },
            commit,
        }
    }

    /// Niente se questa versione di git non sa farlo.
    async fn foresee(&self) -> Option<Foresight> {
        let head = head_of(&self.test);
        let foresight = foresee_merge(&self.git, &self.layout, &head, &self.branch, self.commit);
        let foresight = foresight.await.unwrap();
        foresight.known().is_some().then_some(foresight)
    }

    async fn merge(&self, foresight: &Foresight) -> Result<Rewrite, GitError> {
        let (git, layout) = (&self.git, &self.layout);
        // Anche git, da solo, segue le cartelle rinominate.
        git.follow_folders();
        merge(git, layout, &self.branch, self.commit, "Merge", foresight).await
    }

    /// Per git non c'è nessuna unione da concludere, e lo stage è libero.
    fn assert_not_started(&self) {
        for name in ["MERGE_HEAD", "MERGE_MSG", "index.lock"] {
            assert_eq!(self.test.read(&format!(".git/{name}")), None, "{name}");
        }
    }

    /// Stage, file, risultato e messaggio. Il nome dato all'altra parte può cambiare.
    fn picture(&self) -> Vec<String> {
        let git = |arguments: &[&str]| self.test.git(arguments);
        let mut picture = vec![
            git(&["ls-files", "-z", "--stage"]),
            git(&["status", "--porcelain=v2", "--untracked-files=all"]),
            git(&["log", "-1", "--format=%s%n%b"]),
            git(&["rev-parse", "HEAD^{tree}"]),
        ];
        let names = git(&["ls-files", "-z", "--cached", "--others"]);
        let names = names.split_terminator('\0').filter_map(|name| {
            let content = self.test.read(name)?;
            Some(format!("{name}: {}", String::from_utf8_lossy(&content)))
        });
        picture.extend(names);
        let message = self.test.read(".git/MERGE_MSG").unwrap_or_default();
        picture.push(String::from_utf8_lossy(&message).into_owned());
        let commit = self.commit.to_string();
        let picture = picture.into_iter();
        picture.map(|part| part.replace(&commit, "topic")).collect()
    }
}

#[tokio::test]
async fn the_result_is_the_one_git_would_write() {
    for (shape, theirs, ours) in SHAPES {
        let (one, other) = tokio::join!(Merging::new(*theirs, *ours), Merging::new(*theirs, *ours));
        let before = one.picture();
        let Some(foreseen) = one.foresee().await else {
            // Questa versione non sa farlo.
            return;
        };
        assert_eq!(one.picture(), before, "{shape}: nothing changes yet");
        let (outcome, expected) = tokio::join!(one.merge(&foreseen), other.merge(&LEFT_TO_GIT));
        let (outcome, expected) = (outcome.unwrap(), expected.unwrap());
        assert_eq!(outcome, expected, "{shape}");
        assert_eq!(one.picture(), other.picture(), "{shape}");
        let auto = |test: &TestRepository| test.git(&["rev-parse", "AUTO_MERGE^{tree}"]);
        if outcome == Rewrite::Conflicts {
            assert_ne!(auto(&one.test), "", "{shape}");
        }
    }
}

/// Un altro programma tiene aperto un file, e l'unione si ferma a metà. Se nessuno rimediasse, il commit non deve
/// scartare il lavoro dell'altro branch.
#[cfg(windows)]
#[tokio::test]
async fn half_a_merge_cannot_be_concluded_by_mistake() {
    use std::os::windows::fs::OpenOptionsExt;

    let merging = Merging::new(
        |test| {
            test.write("new.txt", "topic\n");
            test.write("one/first.txt", "TOPIC\n");
        },
        |test| test.write("two/other.txt", "MAIN\n"),
    );
    let merging = merging.await;
    let Some(foreseen) = merging.foresee().await else {
        return;
    };
    let mut options = std::fs::File::options();
    let place = merging.test.work_tree().join("one/first.txt");
    let held = options.read(true).share_mode(3).open(place).unwrap();
    let staged = merging.test.git(&["ls-files", "--stage"]);
    assert!(merging.merge(&foreseen).await.is_err());
    drop(held);
    // Lo stage cambia tutto insieme, o per niente. E per git non c'è nulla da concludere.
    assert_eq!(merging.test.git(&["ls-files", "--stage"]), staged);
    merging.assert_not_started();
}

/// Qualcosa finisce in stage mentre si prepara l'unione: non deve entrare nel suo commit.
#[tokio::test]
async fn what_is_staged_in_the_meantime_does_not_enter_the_merge() {
    let merging = Merging::new(SHAPES[0].1, SHAPES[0].2).await;
    let foreseen = merging.foresee().await.unwrap_or(LEFT_TO_GIT);
    merging.test.write("one/second.txt", "mine\n");
    merging.test.git(&["add", "one/second.txt"]);
    let before = merging.picture();
    let outcome = merging.merge(&foreseen).await.unwrap();
    assert!(matches!(outcome, Rewrite::Blocked { .. }), "{outcome:?}");
    assert_eq!(merging.picture(), before);
    merging.assert_not_started();
}

/// Un commit creato dal terminale mentre Talea calcola: il risultato non lo contiene, e scrivendolo sparirebbe.
#[tokio::test]
async fn a_commit_made_in_the_meantime_is_not_reverted() {
    let merging = Merging::new(SHAPES[0].1, SHAPES[0].2).await;
    let Some(foreseen) = merging.foresee().await else {
        return;
    };
    merging.test.write("two/other.txt", "FIX\n");
    merging.test.write("two/work.txt", "hours of work\n");
    merging.test.commit("Fix");
    let before = merging.picture();
    let outcome = merging.merge(&foreseen).await;
    assert!(
        matches!(outcome, Err(GitError::Outdated { .. })),
        "{outcome:?}"
    );
    assert_eq!(merging.picture(), before);
    assert_eq!(merging.test.git(&["log", "-1", "--format=%s"]), "Fix");
    merging.assert_not_started();
}

/// Un filtro che aspetta `../go`: tiene aperto il momento in cui l'unione scrive i file.
fn with_slow_filter(test: &TestRepository) {
    let slow = "touch ../running; while [ ! -e ../go ]; do sleep 0.05; done; cat";
    for (name, value) in [("smudge", slow), ("clean", "cat")] {
        test.git(&["config", &format!("filter.slow.{name}"), value]);
    }
}

/// Talea si chiude, in ordine o no, mentre git unisce: nessuno legge più che cosa scrive, e git va avanti da solo. Alla
/// fine deve esserci ciò che ci sarebbe comunque stato.
#[tokio::test]
async fn a_merge_goes_on_when_nobody_waits_for_it() {
    const SLOW: &str = "*.big filter=slow\n";
    let shapes: [(Work, Work); 2] = [
        (
            |test| {
                test.write(".gitattributes", SLOW);
                test.write("pic.big", "big\n");
                test.write("one/first.txt", "TOPIC\n");
            },
            |test| test.write("one/first.txt", "MAIN\n"),
        ),
        (
            |test| {
                test.write(".gitattributes", SLOW);
                test.write("pic.big", "big\n");
            },
            |test| test.write("one/first.txt", "MAIN\n"),
        ),
    ];
    for (theirs, ours) in shapes {
        let (one, other) = tokio::join!(Merging::new(theirs, ours), Merging::new(theirs, ours));
        for merging in [&one, &other] {
            with_slow_filter(&merging.test);
        }
        std::fs::write(other.test.parent().join("go"), "").unwrap();
        let expected = other.merge(&LEFT_TO_GIT).await.unwrap();
        let Some(foreseen) = one.foresee().await else {
            return;
        };
        tokio::select! {
            outcome = one.merge(&foreseen) => panic!("{outcome:?}"),
            () = one.test.wait_for("running") => {}
        }
        std::fs::write(one.test.parent().join("go"), "").unwrap();
        let is_over = |test: &TestRepository| {
            let ended = if expected == Rewrite::Conflicts {
                test.read(".git/AUTO_MERGE").is_some() && test.read(".git/MERGE_MODE").is_some()
            } else {
                test.git(&["log", "-1", "--format=%s"]) == "Merge"
            };
            ended && test.read(".git/index.lock").is_none()
        };
        let mut tries = 0;
        while !is_over(&one.test) {
            tries += 1;
            assert!(tries < 200, "{expected:?}: the merge does not end");
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(one.picture(), other.picture(), "{expected:?}");
        let is_announced = one.test.read(".git/MERGE_HEAD").is_some();
        assert_eq!(is_announced, expected == Rewrite::Conflicts);
    }
}

/// Fra le impostazioni di un branch si può chiedere di non registrare le sue unioni. Dal terminale poi le si conclude, ma
/// chi usa Talea si aspetta che un'unione sia finita.
#[tokio::test]
async fn options_of_a_branch_do_not_leave_a_merge_halfway() {
    for option in ["--no-commit", "--squash"] {
        for is_foreseen in [true, false] {
            let merging = Merging::new(SHAPES[0].1, SHAPES[0].2).await;
            let foreseen = merging.foresee().await.filter(|_| is_foreseen);
            merging
                .test
                .git(&["config", "branch.main.mergeOptions", option]);
            let foreseen = foreseen.unwrap_or(LEFT_TO_GIT);
            let outcome = merging.merge(&foreseen).await.unwrap();
            assert_eq!(outcome, Rewrite::Done, "{option}");
            let parents = merging.test.git(&["log", "-1", "--format=%P"]);
            assert_eq!(parents.split(' ').count(), 2, "{option}");
            merging.assert_not_started();
        }
    }
}
