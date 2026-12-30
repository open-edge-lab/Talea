//! Dal terminale qualcuno ha già cominciato un commit, e un suo hook lavora a lungo: il commit arriva mentre Talea sta
//! cambiando gli stessi file. Contiene ciò che c'era quando è cominciato, e resta com'è.

use std::path::PathBuf;
use std::process::{Child, Command};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Step};
use talea_testkit::TestRepository;

use super::{Find, Moment};
use crate::operations::tests::bench::{Bench, with_two_stories};

/// L'hook aspetta di poter finire.
const WAIT: &str = "touch ../waiting; \
    while [ ! -e ../go ] && [ $((tries += 1)) -lt 1200 ]; do sleep 0.05; done";
/// Talea ha già smesso di aspettare che lo stage si liberi.
const TOO_LATE: Duration = Duration::from_millis(4500);

/// Un commit fermo in un suo hook.
struct PendingCommit {
    git: Child,
    go: PathBuf,
}

impl PendingCommit {
    /// Con `--all` git tiene occupato lo stage finché non ha finito.
    async fn start(bench: &Bench, hook: &str, options: &[&str]) -> Self {
        bench.user_hook(hook, WAIT);
        let mut git = Command::new("git");
        git.args(["commit", "--quiet", "--message", "Fix"])
            .args(options);
        git.current_dir(bench.test.work_tree());
        let git = git.envs(bench.test.variables()).spawn().unwrap();
        bench.test.wait_for("waiting").await;
        let go = bench.test.parent().join("go");
        Self { git, go }
    }

    fn end(mut self) {
        std::fs::write(&self.go, "").unwrap();
        assert!(self.git.wait().unwrap().success());
    }

    /// Finisce proprio a quel passo.
    fn ends(self) -> Fault {
        Fault::Meanwhile(Box::new(move || self.end()))
    }

    /// Finisce un po' dopo che sul disco è successo qualcosa. Se non succede, finisce lo stesso.
    fn end_after(
        self,
        has_happened: impl Fn() -> bool + Send + 'static,
        delay: Duration,
    ) -> JoinHandle<()> {
        thread::spawn(move || {
            let start = Instant::now();
            while !has_happened() && start.elapsed() < Duration::from_secs(20) {
                thread::sleep(Duration::from_millis(5));
            }
            thread::sleep(delay);
            self.end();
        })
    }
}

/// `README.md` è cambiato, e `new.txt` è nuovo.
fn all_staged() -> TestRepository {
    let test = with_two_stories();
    test.write("README.md", "mine\n");
    test.write("new.txt", "new\n");
    test.git(&["add", "README.md", "new.txt"]);
    test
}

fn resetting(bench: &Bench, find: Find) -> Moment<'static> {
    Moment {
        operation: "branch.reset_hard",
        input: json!({ "commit": bench.test.git(&["rev-parse", "HEAD~1"]) }),
        step: Step::Changing,
        find,
    }
}

/// Il branch non è tornato indietro, e i due file si vedono come nel commit appena arrivato.
fn assert_as_committed(bench: &Bench, outcome: Result<Value, ErrorCode>, case: &str) {
    let expected = [ErrorCode::FilesChanged, ErrorCode::LocalChangesTrashed];
    let case = format!("{case}: {outcome:?}");
    assert!(outcome.is_err_and(|it| expected.contains(&it)), "{case}");
    assert!(bench.subjects().starts_with("Fix, "), "{case}");
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "", "{case}");
    assert_eq!(bench.text("README.md").as_deref(), Some("mine\n"), "{case}");
    assert_eq!(bench.text("new.txt").as_deref(), Some("new\n"), "{case}");
}

/// Ciò che contiene era già deciso: intanto Talea ha tolto `README.md` dallo stage e dalla cartella, e messo `new.txt`
/// nel cestino.
#[tokio::test]
async fn files_of_a_commit_that_was_under_way_are_all_there() {
    let first: Find = |names| (!names.is_empty()).then_some(0);
    let last: Find = |names| names.iter().rposition(|name| *name == "switch");
    for find in [first, last] {
        let bench = Bench::new(all_staged()).await;
        let twin = Bench::new(all_staged()).await;
        let position = resetting(&twin, find).position(&twin).await;
        let commit = PendingCommit::start(&bench, "commit-msg", &[]).await;
        let moment = resetting(&bench, find);
        let outcome = moment.at(position, &bench, commit.ends()).await;
        assert_as_committed(&bench, outcome, &format!("step {position}"));
    }
}

/// Lo stage è occupato, e Talea aspetta: `new.txt` è già nel cestino quando arriva il commit che lo contiene.
#[tokio::test]
async fn a_new_file_of_a_commit_that_was_under_way_is_there() {
    let bench = Bench::new(all_staged()).await;
    let commit = PendingCommit::start(&bench, "pre-commit", &["--all"]).await;
    let trash = bench.test.parent().join("trash").join("new.txt");
    let ending = commit.end_after(move || trash.exists(), Duration::ZERO);
    let moment = resetting(&bench, |_| None);
    let outcome = bench.try_call(moment.operation, moment.input).await;
    ending.join().unwrap();
    assert_as_committed(&bench, outcome, "waiting");
}

/// Talea ha già tolto il file, poi si stanca di aspettare: il commit arriva mentre lei rimette tutto a posto. Lo stage
/// di prima non gli torna sopra, o il prossimo commit lo toglierebbe.
#[tokio::test]
async fn a_commit_that_makes_talea_give_up_stays() {
    for operation in ["branch.reset_hard", "discard.files", "stash.push"] {
        let test = with_two_stories();
        test.write("README.md", "mine\n");
        let bench = Bench::new(test).await;
        let input = match operation {
            "branch.reset_hard" => resetting(&bench, |_| None).input,
            "stash.push" => json!({ "message": null }),
            _ => json!({ "files": ["README.md"] }),
        };
        let commit = PendingCommit::start(&bench, "pre-commit", &["--all"]).await;
        let file = bench.test.work_tree().join("README.md");
        let ending = commit.end_after(move || !file.exists(), TOO_LATE);
        let outcome = bench.try_call(operation, input).await;
        ending.join().unwrap();
        let case = format!("{operation}: {outcome:?}");
        assert!(bench.subjects().starts_with("Fix, "), "{case}");
        let committed = bench.test.git(&["show", "HEAD:README.md"]);
        assert_eq!(committed, "mine", "{case}");
        let staged = bench.test.git(&["diff", "--cached", "--name-only"]);
        assert_eq!(staged, "", "{case}");
        if outcome.is_err() {
            let file = bench.text("README.md");
            assert_eq!(file.as_deref(), Some("mine\n"), "{case}");
        }
    }
}
