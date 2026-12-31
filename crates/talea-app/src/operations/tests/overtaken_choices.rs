//! Dal terminale si va avanti proprio mentre Talea cambia un file in conflitto. A qualunque passo succeda, il risultato
//! è quello di uno dei due ordini possibili: prima uno e poi l'altro. Se no nello stage potrebbe tornare un conflitto
//! ormai concluso, al posto di quello nuovo.

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Faults, Step};
use talea_testkit::TestRepository;

use super::bench::{Bench, side, with_conflict};
use super::composed::compose;

const NAME: &str = "shared.txt";
const STEPS: [Step; 3] = [Step::Reading, Step::Changing, Step::Writing];

/// Che cosa fa Talea, e che cosa succede intanto nel terminale.
#[derive(Clone, Copy)]
struct Race<'a> {
    start: &'a TestRepository,
    /// Ciò che l'utente ha già fatto con Talea.
    before: &'static [&'static str],
    choice: &'static str,
    terminal: &'static [&'static [&'static str]],
}

/// Un'unione ferma sul conflitto di `shared.txt`.
fn merge() -> TestRepository {
    let test = with_conflict();
    test.git_expecting_failure(&["merge", "--quiet", "topic"]);
    test
}

/// Un rebase fermo sul primo di due commit che cambiano la stessa riga: concluso lui, si ferma sul secondo.
fn rebase() -> TestRepository {
    let test = with_conflict();
    test.git(&["switch", "--quiet", "topic"]);
    test.write(NAME, "AGAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Again");
    test.git_expecting_failure(&["rebase", "--quiet", "main"]);
    test
}

const CONTINUE: &[&[&str]] = &[&["rebase", "--continue"]];
const STAGE_AND_CONTINUE: &[&[&str]] = &[&["add", NAME], &["rebase", "--continue"]];
const COMMIT: &[&[&str]] = &[&["commit", "--quiet", "--all", "--message", "Terminal"]];

impl Race<'_> {
    /// Il repository com'è un attimo prima della scelta, e la scelta.
    async fn ready(&self) -> (Bench, &'static str, Value) {
        let start = self.start.duplicate();
        // Dopo una copia git deve riguardare i file: se no crede che siano cambiati, e non torna indietro.
        start.git(&["status", "--porcelain"]);
        let bench = Bench::new(start).await;
        for choice in self.before {
            let (operation, input) = asking(&bench, choice).await;
            bench.call(operation, input).await;
        }
        let (operation, input) = asking(&bench, self.choice).await;
        (bench, operation, input)
    }

    /// Vero se il terminale ha potuto fare tutto: mentre Talea cambia lo stage, `git` si rifiuta.
    fn act(self, bench: &Bench) -> impl FnOnce() -> bool + Send + use<> {
        let (folder, variables) = (bench.test.work_tree().to_owned(), bench.test.variables());
        let terminal = self.terminal;
        move || {
            terminal.iter().all(|arguments| {
                let mut git = Command::new("git");
                git.args(*arguments).current_dir(&folder);
                git.envs(variables.clone()).env("GIT_EDITOR", ":");
                let output = git.output().unwrap();
                let said = String::from_utf8_lossy(&output.stderr);
                // Fermarsi sul conflitto dopo è riuscire.
                output.status.success() || said.contains("could not apply")
            })
        }
    }

    /// Che cosa resta facendo le due cose una dopo l'altra, e facendone una sola.
    async fn in_order(self) -> Expected {
        let (bench, operation, input) = self.ready().await;
        let untouched = picture(&bench);
        bench.call(operation, input).await;
        let only_talea = picture(&bench);
        // Con il conflitto riaperto si rifiuta, ed è giusto così.
        let _ = self.act(&bench)();
        let talea_first = picture(&bench);
        let (bench, operation, input) = self.ready().await;
        assert!(self.act(&bench)(), "the terminal can go on");
        let only_terminal = picture(&bench);
        let after = bench.try_call(operation, input).await;
        println!("after the terminal: {after:?}");
        Expected {
            untouched,
            only_talea,
            only_terminal,
            talea_first,
            terminal_first: picture(&bench),
        }
    }

    async fn count_steps(self) -> Vec<(Step, usize)> {
        let (bench, operation, input) = self.ready().await;
        let faults = Faults::default();
        faults.during(bench.call(operation, input)).await.unwrap();
        STEPS.map(|step| (step, faults.reached(step).len())).into()
    }

    async fn run(self) {
        let expected = self.in_order().await;
        for (step, count) in self.count_steps().await {
            for position in 0..count {
                let (bench, operation, input) = self.ready().await;
                let has_gone_on = Arc::new(AtomicBool::new(false));
                let act = self.act(&bench);
                let result = Arc::clone(&has_gone_on);
                let terminal = move || result.store(act(), Ordering::SeqCst);
                let faults = Faults::at(step, position, Fault::Meanwhile(Box::new(terminal)));
                let outcome = faults.during(bench.try_call(operation, input)).await;
                let outcome = outcome.unwrap();
                assert!(faults.has_happened(), "{step:?} {position}");
                let has_gone_on = has_gone_on.load(Ordering::SeqCst);
                let context =
                    format!("{step:?} {position}: {outcome:?}, terminal went on: {has_gone_on}");
                println!("{context}");
                expected.check(&picture(&bench), (&outcome, has_gone_on), &context);
            }
        }
    }
}

struct Expected {
    untouched: Vec<String>,
    only_talea: Vec<String>,
    only_terminal: Vec<String>,
    talea_first: Vec<String>,
    terminal_first: Vec<String>,
}

impl Expected {
    fn check(
        &self,
        found: &Vec<String>,
        (outcome, has_gone_on): (&Result<Value, ErrorCode>, bool),
        context: &str,
    ) {
        let possible = match (outcome, has_gone_on) {
            (Ok(_), true) => vec![&self.talea_first, &self.terminal_first],
            (Err(_), true) => vec![&self.only_terminal],
            (Ok(_), false) => vec![&self.only_talea],
            (Err(_), false) => vec![&self.untouched],
        };
        assert!(
            possible.contains(&found),
            "{context}\nfound: {found:#?}\npossible: {possible:#?}"
        );
    }
}

/// L'operazione, e ciò che riceve da chi guarda il conflitto adesso.
async fn asking(bench: &Bench, choice: &str) -> (&'static str, Value) {
    let file = json!({ "path": NAME });
    match choice {
        "ours" => ("conflict.choose", side("ours")),
        "theirs" => ("conflict.choose", side("theirs")),
        "reopen" => ("conflict.reopen", file),
        "edited" => {
            bench.test.write(NAME, "by hand\n");
            ("conflict.resolve", file)
        }
        "staged" => {
            bench.test.write(NAME, "by hand\n");
            ("stage.files", json!({ "files": [NAME] }))
        }
        "undo" => {
            let next = bench.call("undo.next", json!({})).await;
            ("undo.last", json!({ "step": next["step"] }))
        }
        _ => {
            let seen = bench.call("conflict.read", file).await;
            let text = compose(&seen, &["theirs", "ours"]);
            let input = json!({ "path": NAME, "text": text, "version": seen["version"] });
            ("conflict.write", input)
        }
    }
}

/// Tutto tranne gli identificatori dei commit, che dipendono dall'ora.
fn picture(bench: &Bench) -> Vec<String> {
    let test = &bench.test;
    let git_folder = test.work_tree().join(".git");
    let step = std::fs::read_to_string(git_folder.join("rebase-merge/msgnum"));
    let mut picture = vec![
        test.git(&["log", "--format=%s %T"]),
        test.git(&["ls-files", "--stage"]),
        test.git(&["ls-files", "--others"]),
        format!("{:?}", bench.text(NAME)),
        format!("rebasing {:?}", step.ok()),
    ];
    picture.push(format!(
        "merging {}",
        git_folder.join("MERGE_HEAD").exists()
    ));
    picture
}

macro_rules! races {
    ($($name:ident: $start:ident after $before:expr, $choice:literal while $terminal:expr;)*) => {
        $(
            #[tokio::test]
            async fn $name() {
                let race = Race {
                    start: &$start(),
                    before: &$before,
                    choice: $choice,
                    terminal: $terminal,
                };
                race.run().await;
            }
        )*
    };
}

races! {
    changing_side_while_the_rebase_goes_on: rebase after ["ours"], "theirs" while CONTINUE;
    composing_again_while_the_rebase_goes_on: rebase after ["ours"], "composed" while CONTINUE;
    reopening_while_the_rebase_goes_on: rebase after ["ours"], "reopen" while CONTINUE;
    undoing_while_the_rebase_goes_on: rebase after ["ours"], "undo" while CONTINUE;
    accepting_while_the_rebase_goes_on: rebase after [], "edited" while STAGE_AND_CONTINUE;
    staging_while_the_rebase_goes_on: rebase after [], "staged" while STAGE_AND_CONTINUE;
    composing_while_the_commit_is_skipped: rebase after [], "composed" while &[&["rebase", "--skip"]];
    choosing_while_the_rebase_is_given_up: rebase after [], "theirs" while &[&["rebase", "--abort"]];
    choosing_while_everything_is_committed: merge after [], "theirs" while COMMIT;
    reopening_while_everything_is_committed: merge after ["ours"], "reopen" while COMMIT;
    undoing_while_everything_is_committed: merge after ["composed"], "undo" while COMMIT;
    composing_while_the_merge_is_given_up: merge after [], "composed" while &[&["merge", "--abort"]];
}
