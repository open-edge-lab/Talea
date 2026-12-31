//! Un commit cominciato dal terminale, fermo in un suo hook finché la prova non lo lascia finire.

use std::path::PathBuf;
use std::process::{Child, Command};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use talea_git::faults::Fault;

use crate::operations::tests::bench::Bench;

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

/// Un commit che deve ancora cominciare.
pub(super) struct NextCommit {
    git: Command,
    go: PathBuf,
}

impl NextCommit {
    pub(super) fn begin(mut self) -> PendingCommit {
        PendingCommit {
            git: self.git.spawn().unwrap(),
            go: self.go,
        }
    }
}

/// Un commit fermo in un suo hook.
pub(super) struct PendingCommit {
    git: Child,
    go: PathBuf,
}

impl PendingCommit {
    /// Con `--all` git tiene occupato lo stage finché non ha finito.
    pub(super) async fn start(bench: &Bench, hook: &str, options: &[&str]) -> Self {
        let commit = Self::prepare(bench, hook, options).begin();
        bench.test.wait_for("waiting").await;
        commit
    }

    pub(super) fn prepare(bench: &Bench, hook: &str, options: &[&str]) -> NextCommit {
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
        git.envs(bench.test.variables());
        let go = bench.test.parent().join("go");
        NextCommit { git, go }
    }

    pub(super) fn end(mut self) {
        std::fs::write(&self.go, "").unwrap();
        assert!(self.git.wait().unwrap().success());
    }

    /// Finisce proprio a quel passo.
    pub(super) fn ends(self) -> Fault {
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
