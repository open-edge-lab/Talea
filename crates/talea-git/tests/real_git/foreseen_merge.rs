//! Unioni calcolate prima di cominciarle: il risultato deve essere quello che scriverebbe git da solo.

mod disturbed;

use talea_core::{AnyBranch, CommitId, ReferenceName, RepositoryLayout};
use talea_git::{ChangingGit, Foresight, GitError, Rewrite, foresee_merge, merge};
use talea_testkit::TestRepository;
use tokio::task::JoinSet;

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

/// Una forma alla volta durerebbe un minuto: ne avanzano alcune insieme. Tutte sarebbero troppe: con un centinaio di
/// processi git non risponde più in tempo.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_result_is_the_one_git_would_write() {
    const TOGETHER: usize = 4;
    let mut comparing = JoinSet::new();
    for first in 0..TOGETHER {
        comparing.spawn(async move {
            for (shape, theirs, ours) in SHAPES.iter().skip(first).step_by(TOGETHER) {
                compare(shape, *theirs, *ours).await;
            }
        });
    }
    comparing.join_all().await;
}

async fn compare(shape: &str, theirs: Work, ours: Work) {
    let (one, other) = tokio::join!(Merging::new(theirs, ours), Merging::new(theirs, ours));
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
    if outcome == Rewrite::Conflicts {
        let remembered = one.test.git(&["rev-parse", "AUTO_MERGE^{tree}"]);
        assert_ne!(remembered, "", "{shape}");
    }
}
