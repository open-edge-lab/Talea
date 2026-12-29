//! Qualcuno salva un file, crea un commit o cambia branch proprio fra due passi di Talea. Ognuno di questi momenti dura
//! qualche millesimo: qui si sceglie quale.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Faults, Step};
use talea_testkit::TestRepository;

use super::bench::{Bench, done, merge_topic as merge, rebase_topic as rebase, with_two_stories};
use super::pulling::{self, lines};

/// Un'operazione di prova, e il passo a cui deve succedere altro.
struct Moment<'a> {
    operation: &'a str,
    input: Value,
    step: Step,
    find: Find,
}

/// Riconosce un passo fra tutti quelli dell'operazione.
type Find = fn(&[&'static str]) -> Option<usize>;

impl Moment<'_> {
    /// La stessa operazione, in un repository identico, dice dove si trova il passo.
    async fn position(&self, twin: &Bench) -> usize {
        let count = Faults::default();
        let input = self.input.clone();
        count.during(twin.try_call(self.operation, input)).await;
        let reached = count.reached(self.step);
        println!("{reached:?}");
        (self.find)(&reached).unwrap()
    }

    async fn with(self, bench: &Bench, twin: &Bench, fault: Fault) -> Result<Value, ErrorCode> {
        let faults = Faults::at(self.step, self.position(twin).await, fault);
        let outcome = faults.during(bench.try_call(self.operation, self.input));
        let outcome = outcome.await.unwrap();
        assert!(faults.has_happened(), "it is not the right moment");
        outcome
    }
}

/// Ciò che fa l'utente intanto, dal terminale e con un editor.
struct Elsewhere {
    folder: PathBuf,
    variables: Vec<(&'static str, OsString)>,
}

impl Elsewhere {
    fn of(bench: &Bench) -> Self {
        Self {
            folder: bench.test.work_tree().to_owned(),
            variables: bench.test.variables(),
        }
    }

    fn does(self, work: impl FnOnce(Self) + Send + 'static) -> Fault {
        Fault::Meanwhile(Box::new(move || work(self)))
    }

    fn write(&self, name: &str, content: &str) {
        std::fs::write(self.folder.join(name), content).unwrap();
    }

    fn git(&self, arguments: &[&str]) {
        let mut git = Command::new("git");
        git.args(arguments).current_dir(&self.folder);
        let done = git.envs(self.variables.clone()).status().unwrap();
        assert!(done.success(), "{arguments:?}");
    }
}

/// `shared.txt` si scontra con `topic`: le modifiche restano nello stash.
fn with_a_clash() -> TestRepository {
    let test = with_two_stories();
    test.write("shared.txt", "MINE\nb\nc\nd\ne\nf\ng\nh\n");
    test
}

fn last(names: &[&'static str], wanted: &str) -> Option<usize> {
    names.iter().rposition(|name| *name == wanted)
}

/// Il file salvato mentre le modifiche provavano a tornare non l'ha scritto l'operazione: Annulla non lo tocca.
#[tokio::test]
async fn undo_keeps_what_was_saved_while_the_changes_were_coming_back() {
    const NEWEST: &str = "typed just now\n";
    let bench = Bench::new(with_a_clash()).await;
    let twin = Bench::new(with_a_clash()).await;
    let coming_back = Moment {
        operation: "merge.start",
        input: merge("put_aside"),
        step: Step::Changing,
        find: |names| last(names, "stash"),
    };
    let saving = Elsewhere::of(&bench).does(|here| here.write("shared.txt", NEWEST));
    let outcome = coming_back.with(&bench, &twin, saving).await;
    assert_eq!(outcome, Ok(done(true)));
    assert_eq!(bench.text("shared.txt").as_deref(), Some(NEWEST));
    let undone = bench.try_call("undo.last", json!({})).await;
    let now = bench.text("shared.txt");
    assert_eq!(now.as_deref(), Some(NEWEST), "{undone:?}");
    assert_eq!(bench.stashes(), 1);
}

/// Una versione che era in stage torna sopra al commit che è appena arrivato dal terminale, non al suo posto.
#[tokio::test]
async fn what_was_staged_does_not_take_away_a_commit_made_right_then() {
    let team = async || {
        let team = pulling::team().await;
        team.colleague_sends("other.txt", &lines(&[(2, "THEIRS")]));
        team.fetch().await;
        let test = &team.bench.test;
        test.write("other.txt", &lines(&[(9, "MINE")]));
        test.write("shared.txt", &lines(&[(9, "STAGED")]));
        test.git(&["add", "shared.txt"]);
        test.write("shared.txt", &lines(&[(9, "STAGED"), (12, "WORK")]));
        team
    };
    let (team, twin) = (team().await, team().await);
    let bench = &team.bench;
    let coming_back = Moment {
        operation: "pull.merge",
        input: json!({}),
        step: Step::Changing,
        // Dopo che lo stash è tornato lo si elimina.
        find: |names| last(&names[..last(names, "stash")?], "stash"),
    };
    let committing = Elsewhere::of(bench).does(|here| {
        here.write("shared.txt", &lines(&[(4, "COMMITTED")]));
        here.git(&["commit", "--quiet", "--all", "--message", "Fix"]);
    });
    let outcome = coming_back.with(bench, &twin.bench, committing).await;
    let staged = bench.test.git(&["show", ":shared.txt"]) + "\n";
    assert!(staged.contains("COMMITTED"), "{outcome:?}\n{staged}");
    let everything = lines(&[(4, "COMMITTED"), (9, "STAGED"), (12, "WORK")]);
    assert_eq!(bench.text("shared.txt"), Some(everything), "{outcome:?}");
}

/// Un pull riguarda il branch per cui si è scaricato: un altro, scelto un attimo prima, resta dov'è.
#[tokio::test]
async fn a_pull_does_not_go_into_a_branch_chosen_right_then() {
    let team = async || {
        let team = pulling::team().await;
        team.bench.test.git(&["branch", "release"]);
        team.colleague_sends("other.txt", &lines(&[(2, "THEIRS")]));
        team
    };
    for operation in ["pull.merge", "pull.rebase"] {
        let (team, twin) = (team().await, team().await);
        let bench = &team.bench;
        let before = bench.test.git(&["rev-parse", "main", "release"]);
        let starting = Moment {
            operation,
            input: json!({}),
            step: Step::Reading,
            // Lo stato di tutti i file si legge un attimo prima di toccarne qualcuno.
            find: |names| names.iter().position(|name| *name == "status"),
        };
        let switching =
            Elsewhere::of(bench).does(|here| here.git(&["switch", "--quiet", "release"]));
        let outcome = starting.with(bench, &twin.bench, switching).await;
        assert_eq!(outcome, Err(ErrorCode::FilesChanged), "{operation}");
        let after = bench.test.git(&["rev-parse", "main", "release"]);
        assert_eq!(after, before, "{operation}");
    }
}

/// Lo stesso, mentre Talea sta mettendo da parte le modifiche: senza di loro dal terminale si cambia branch più
/// facilmente.
#[tokio::test]
async fn changes_put_aside_come_back_in_the_branch_chosen_right_then() {
    let team = async || {
        let team = pulling::team().await;
        team.bench.test.git(&["branch", "release"]);
        team.colleague_sends("other.txt", &lines(&[(2, "THEIRS")]));
        team.bench.test.write("other.txt", &lines(&[(9, "MINE")]));
        team
    };
    for operation in ["pull.merge", "pull.rebase"] {
        let (team, twin) = (team().await, team().await);
        let bench = &team.bench;
        let before = bench.test.git(&["rev-parse", "main", "release"]);
        let putting_aside = Moment {
            operation,
            input: json!({}),
            step: Step::Reading,
            // Lo stato si rilegge quando le modifiche non ci sono più.
            find: |names| {
                let first = names.iter().position(|name| *name == "status")?;
                let later = names.iter().skip(first + 1);
                Some(first + 1 + later.clone().position(|name| *name == "status")?)
            },
        };
        let switching =
            Elsewhere::of(bench).does(|here| here.git(&["switch", "--quiet", "release"]));
        let outcome = putting_aside.with(bench, &twin.bench, switching).await;
        assert_eq!(outcome, Err(ErrorCode::FilesChanged), "{operation}");
        let after = bench.test.git(&["rev-parse", "main", "release"]);
        assert_eq!(after, before, "{operation}");
        let mine = Some(lines(&[(9, "MINE")]));
        assert_eq!(bench.text("other.txt"), mine, "{operation}");
        assert_eq!(bench.stashes(), 0, "{operation}");
    }
}

/// Il file che l'utente salva mentre Talea conclude il ritorno delle sue modifiche, dopo un pull, non l'ha scritto
/// l'operazione: annullando finisce in uno stash.
#[tokio::test]
async fn undo_keeps_what_was_saved_while_a_return_was_concluded() {
    const NEWEST: &str = "typed just now\n";
    let team = async || {
        let team = pulling::team().await;
        team.colleague_sends("shared.txt", &lines(&[(2, "THEIRS")]));
        team.bench.test.write("shared.txt", &lines(&[(2, "MINE")]));
        assert_eq!(team.pull("merge").await["kind"], "conflicts");
        let mine = json!({ "path": "shared.txt", "side": "theirs" });
        team.bench.call("conflict.choose", mine).await;
        team
    };
    let (team, twin) = (team().await, team().await);
    let bench = &team.bench;
    let concluding = Moment {
        operation: "paused.continue",
        input: json!({}),
        step: Step::Changing,
        // Si è già guardato se nei file ci fosse qualcosa di scritto a mano.
        find: |names| names.iter().position(|name| *name != "config"),
    };
    let saving = Elsewhere::of(bench).does(|here| here.write("shared.txt", NEWEST));
    let outcome = concluding.with(bench, &twin.bench, saving).await;
    assert_eq!(outcome.unwrap()["kind"], "done");
    assert_eq!(bench.text("shared.txt").as_deref(), Some(NEWEST));
    let undone = bench.call("undo.last", json!({})).await;
    assert_eq!(undone["areChoicesStashed"], true);
    let kept = bench.test.git(&["show", "stash@{0}:shared.txt"]);
    assert_eq!(kept + "\n", NEWEST);
}

/// Un commit fatto dal terminale appena Talea ha creato il suo.
#[tokio::test]
async fn undo_of_a_commit_keeps_one_made_right_after() {
    let moments: [Find; 2] = [
        |names| Some(last(names, "log")? - 1),
        |names| last(names, "log"),
    ];
    for (index, find) in moments.into_iter().enumerate() {
        let ready = || {
            let test = TestRepository::with_commit();
            test.write("mine.txt", "mine\n");
            test
        };
        let (bench, twin) = (Bench::new(ready()).await, Bench::new(ready()).await);
        let looking = Moment {
            operation: "commit.create",
            input: json!({ "message": "Mine", "files": ["mine.txt"] }),
            step: Step::Reading,
            find,
        };
        let committing = Elsewhere::of(&bench).does(|here| {
            let commit = ["commit", "--quiet", "--allow-empty", "--message", "Fix"];
            here.git(&commit);
        });
        let outcome = looking.with(&bench, &twin, committing).await;
        assert!(outcome.is_ok(), "{index}: {outcome:?}");
        let undone = bench.try_call("undo.last", json!({})).await;
        let subjects = bench.subjects();
        assert!(
            subjects.starts_with("Fix, Mine"),
            "{index}: {undone:?} {subjects}"
        );
    }
}

/// Un commit fatto dal terminale appena l'operazione è riuscita, mentre Talea guarda dove è arrivata.
#[tokio::test]
async fn undo_keeps_a_commit_made_right_after_the_operation() {
    // Prima di leggere dove si trova la testa, e poi chi l'ha spostata.
    let moments: [Find; 2] = [
        |names| Some(last(names, "log")? - 1),
        |names| last(names, "log"),
    ];
    for (index, find) in moments.into_iter().enumerate() {
        let (bench, twin) = (
            Bench::new(with_two_stories()).await,
            Bench::new(with_two_stories()).await,
        );
        let looking = Moment {
            operation: "merge.start",
            input: merge("keep"),
            step: Step::Reading,
            find,
        };
        let committing = Elsewhere::of(&bench).does(|here| {
            let commit = ["commit", "--quiet", "--allow-empty", "--message", "Fix"];
            here.git(&commit);
        });
        let outcome = looking.with(&bench, &twin, committing).await;
        assert_eq!(outcome, Ok(done(false)), "{index}");
        let undone = bench.try_call("undo.last", json!({})).await;
        let subjects = bench.subjects();
        assert!(
            subjects.starts_with("Fix, "),
            "{index}: {undone:?} {subjects}"
        );
    }
}

/// Il rebase è riuscito, e ha spostato anche `middle`: se ciò che viene dopo non riesce restano insieme.
#[tokio::test]
async fn branches_moved_together_stay_together() {
    let stacked = || {
        let test = with_two_stories();
        test.git(&["branch", "middle"]);
        test.write("top.txt", "top\n");
        test.commit("Top");
        test.git(&["config", "rebase.updateRefs", "true"]);
        test
    };
    let (bench, twin) = (Bench::new(stacked()).await, Bench::new(stacked()).await);
    let before = twin.test.git(&["rev-parse", "middle"]);
    let looking = Moment {
        operation: "rebase.start",
        input: rebase("keep"),
        step: Step::Reading,
        find: |names| last(names, "for-each-ref"),
    };
    let outcome = looking.with(&bench, &twin, Fault::Fail).await;
    assert!(outcome.is_err(), "{outcome:?}");
    // Con la 2.37 git non conosce ancora questa impostazione.
    let is_moved = twin.test.git(&["rev-parse", "middle"]) != before;
    if is_moved {
        let parent = bench.test.git(&["rev-parse", "main~1"]);
        assert_eq!(bench.test.git(&["rev-parse", "middle"]), parent);
    }
}
