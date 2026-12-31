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

/// L'hook aspetta di poter finire. Intanto guarda se nella cartella manca qualcosa, e alla fine registra ciò che vede,
/// come fa chi sistema i file prima di un commit.
const WAIT: &str = "touch ../waiting; \
    while [ ! -e ../go ] && [ $((tries += 1)) -lt 1200 ]; do \
    [ -e README.md ] || touch ../missing; sleep 0.05; done; git add --update";
/// Lo stesso, senza toccare nulla.
const ONLY_WAIT: &str = "touch ../waiting; \
    while [ ! -e ../go ] && [ $((tries += 1)) -lt 1200 ]; do sleep 0.05; done";
/// Talea ha già smesso di aspettare che lo stage si liberi.
pub(super) const TOO_LATE: Duration = Duration::from_millis(4500);

/// Un commit fermo in un suo hook.
pub(super) struct PendingCommit {
    git: Child,
    go: PathBuf,
}

impl PendingCommit {
    /// Con `--all` git tiene occupato lo stage finché non ha finito.
    pub(super) async fn start(bench: &Bench, hook: &str, options: &[&str]) -> Self {
        let script = if hook == "pre-commit" {
            WAIT
        } else {
            ONLY_WAIT
        };
        bench.user_hook(hook, script);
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
    pub(super) fn end_after(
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

/// Nel commit in corso un file è eliminato, e un altro ha cambiato nome: quelli che Talea stava rimettendo non tornano.
/// Resta invece quello che l'utente ha tolto solo da git, come un file di password.
#[tokio::test]
async fn files_that_the_commit_takes_away_do_not_come_back() {
    let changed = || {
        let test = with_two_stories();
        test.write("gone.txt", "gone\n");
        test.write("old.txt", "a file with a name\n");
        test.write("keep.env", "secret\n");
        test.write("Case.txt", "only the case changes\n");
        test.commit("More");
        test.git(&["rm", "--quiet", "--cached", "keep.env"]);
        test.git(&["mv", "Case.txt", "case.txt"]);
        test.git(&["rm", "--quiet", "gone.txt"]);
        test.git(&["mv", "old.txt", "renamed.txt"]);
        test
    };
    let last: Find = |names| names.iter().rposition(|name| *name == "switch");
    let bench = Bench::new(changed()).await;
    let twin = Bench::new(changed()).await;
    let position = resetting(&twin, last).position(&twin).await;
    let commit = PendingCommit::start(&bench, "commit-msg", &[]).await;
    let moment = resetting(&bench, last);
    let outcome = moment.at(position, &bench, commit.ends()).await;
    assert_eq!(outcome, Err(ErrorCode::FilesChanged));
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "?? keep.env");
    assert_eq!(bench.text("keep.env").as_deref(), Some("secret\n"));
    assert!(bench.text("case.txt").is_some());
    assert_eq!(bench.text("gone.txt"), None);
    assert_eq!(bench.text("old.txt"), None);
    assert!(bench.text("renamed.txt").is_some());
}

/// Un hook può guardare la cartella mentre lavora, e registrare ciò che ci vede: finché lo stage è occupato Talea non
/// toglie nulla.
#[tokio::test]
async fn a_hook_never_misses_a_file() {
    for operation in ["branch.reset_hard", "discard.all", "stash.push"] {
        let bench = Bench::new(all_staged()).await;
        bench.test.git(&["reset", "--quiet"]);
        std::fs::remove_file(bench.test.work_tree().join("new.txt")).unwrap();
        let input = match operation {
            "branch.reset_hard" => resetting(&bench, |_| None).input,
            "stash.push" => json!({ "message": null }),
            _ => json!({}),
        };
        let commit = PendingCommit::start(&bench, "pre-commit", &["--all"]).await;
        let ending = commit.end_after(|| true, TOO_LATE);
        let outcome = bench.try_call(operation, input).await;
        ending.join().unwrap();
        // Con il PC carico il commit può finire prima che Talea si stanchi di aspettare.
        let refusals = [ErrorCode::RepositoryBusy, ErrorCode::FilesChanged];
        let is_refused = outcome.as_ref().is_err_and(|code| refusals.contains(code));
        assert!(
            is_refused || operation == "stash.push",
            "{operation}: {outcome:?}"
        );
        let missing = bench.test.parent().join("missing");
        assert!(!missing.exists(), "{operation}");
        let committed = bench.test.git(&["show", "HEAD:README.md"]);
        assert_eq!(committed, "mine", "{operation}");
        assert_eq!(
            bench.test.git(&["status", "--porcelain"]),
            "",
            "{operation}"
        );
    }
}

/// Lo stage viene occupato proprio quando il file non c'è già più: torna subito, prima di aspettare che si liberi.
#[tokio::test]
async fn a_file_is_back_before_waiting_for_anybody() {
    let test = with_two_stories();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let root = bench.test.work_tree().to_owned();
    let (file, lock) = (root.join("README.md"), root.join(".git/index.lock"));
    let (sender, was_back) = std::sync::mpsc::channel();
    let occupying = Fault::Meanwhile(Box::new(move || {
        assert!(!file.exists());
        std::fs::write(&lock, "").unwrap();
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(5));
            sender.send(file.exists()).unwrap();
            std::fs::remove_file(lock).unwrap();
        });
    }));
    let writing = Moment {
        operation: "branch.reset_hard",
        input: resetting(&bench, |_| None).input,
        step: Step::Changing,
        find: |_| None,
    };
    let outcome = writing.at(0, &bench, occupying).await;
    assert!(outcome.is_err(), "{outcome:?}");
    assert!(was_back.recv().unwrap());
    assert_eq!(bench.text("README.md").as_deref(), Some("mine\n"));
    assert_eq!(bench.test.git(&["diff", "--cached", "--name-only"]), "");
}

/// `discard.files` non ha bisogno dello stage, e finisce mentre il commit è in corso: resta quello, e ciò che si è
/// scartato è una modifica.
#[tokio::test]
async fn a_commit_under_way_does_not_stop_a_discard() {
    let test = with_two_stories();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let commit = PendingCommit::start(&bench, "pre-commit", &["--all"]).await;
    let ending = commit.end_after(|| true, TOO_LATE);
    let discarding = json!({ "files": ["README.md"] });
    assert_eq!(
        bench.try_call("discard.files", discarding).await,
        Ok(Value::Null)
    );
    ending.join().unwrap();
    assert!(bench.subjects().starts_with("Fix, "));
    assert_eq!(bench.test.git(&["diff", "--cached", "--name-only"]), "");
}

/// Mentre Talea aspetta lo stage arriva un commit, con dentro proprio ciò che si voleva scartare: resta lì.
#[tokio::test]
async fn whatever_was_just_committed_is_not_discarded() {
    for operation in ["branch.reset_hard", "discard.all", "stash.push"] {
        let bench = Bench::new(all_staged()).await;
        bench.test.write("README.md", "mine again\n");
        let input = match operation {
            "branch.reset_hard" => resetting(&bench, |_| None).input,
            "stash.push" => json!({ "message": null }),
            _ => json!({}),
        };
        let commit = PendingCommit::start(&bench, "pre-commit", &["--all"]).await;
        let ending = commit.end_after(|| true, Duration::from_secs(1));
        let outcome = bench.try_call(operation, input).await;
        ending.join().unwrap();
        if operation != "stash.push" {
            assert_eq!(outcome, Err(ErrorCode::FilesChanged), "{operation}");
        }
        assert_eq!(
            bench.text("README.md").as_deref(),
            Some("mine again\n"),
            "{operation}"
        );
        assert!(bench.text("new.txt").is_some(), "{operation}");
        assert!(bench.subjects().starts_with("Fix, "), "{operation}");
        assert_eq!(
            bench.test.git(&["status", "--porcelain"]),
            "",
            "{operation}"
        );
    }
}

/// Qualcuno prende lo stage quando i file sono già tornati all'ultimo commit, e non lo lascia più: ciò che si voleva
/// scartare torna lo stesso nella cartella.
#[tokio::test]
async fn files_come_back_even_if_the_stage_stays_busy() {
    let last: Find = |names| names.iter().rposition(|name| *name == "switch");
    let changed = || {
        let test = with_two_stories();
        test.write("README.md", "mine\n");
        test
    };
    let bench = Bench::new(changed()).await;
    let twin = Bench::new(changed()).await;
    let position = resetting(&twin, last).position(&twin).await;
    let lock = bench.test.work_tree().join(".git/index.lock");
    let place = lock.clone();
    let occupying = Fault::Meanwhile(Box::new(move || std::fs::write(&place, "").unwrap()));
    let moment = resetting(&bench, last);
    let outcome = moment.at(position, &bench, occupying).await;
    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(bench.text("README.md").as_deref(), Some("mine\n"));
    std::fs::remove_file(lock).unwrap();
    assert_eq!(bench.test.git(&["status", "--porcelain"]), " M README.md");
}
