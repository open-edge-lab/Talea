//! Un'operazione a cui qualcosa va storto, in ognuno dei suoi passi: Talea si chiude, un comando non riesce, l'utente
//! scrive proprio in quel momento. Poi si fa ciò che propone l'interfaccia, e non deve mancare nulla.

mod once_lost;
mod scenes;

use std::env;
use std::sync::Arc;

use serde_json::json;
use talea_core::ErrorCode;
use talea_git::faults::{Faults, Step};
use talea_testkit::TestRepository;
use tokio::runtime::Runtime;

use self::once_lost::ONCE_LOST;
use self::scenes::{Action, SCENES, Scene};
use super::chance::both_versions;
use super::many::{Case, try_out, try_out_everything};
use super::shapes::SAME_LINES;
use super::state::State;
use super::trial::{takes_away_theirs, tell};
use super::troubles::{Trouble, Troubled};
use crate::operations::tests::bench::Bench;

/// Che cosa fa l'utente se dopo resta un'operazione in pausa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reaction {
    /// Se invece è riuscita, la annulla.
    GivesUp,
    GoesOn,
}

impl Reaction {
    /// Provarle sempre entrambe durerebbe il doppio: per lo stesso passo si alternano, con guasti diversi. E al passo
    /// dopo si scambiano.
    fn usual_at(place: usize) -> Self {
        if place.is_multiple_of(2) {
            Self::GivesUp
        } else {
            Self::GoesOn
        }
    }
}

struct Interruption {
    scene: &'static Scene,
    start: Arc<TestRepository>,
    /// Com'è all'inizio, e alla fine se nulla va storto.
    untouched: Arc<State>,
    complete: Arc<State>,
    trouble: Trouble,
    step: Step,
    /// Quanti altri passi come questo vengono prima, e che comando è.
    after: usize,
    command: &'static str,
    reaction: Reaction,
    was_once_lost: bool,
}

impl Case for Interruption {
    fn name(&self) -> String {
        let Self {
            scene,
            trouble,
            step,
            after,
            command,
            reaction,
            ..
        } = self;
        let scene = scene.name;
        format!("{scene}, {trouble:?} at {step:?} {after} ({command}), {reaction:?}")
    }

    async fn run(&self) -> Vec<String> {
        let bench = self.scene.reached(&self.start).await;
        let before = State::of(&bench).await;
        tell(&bench, "before", &());
        let mut words = self.untouched.words();
        if self.scene.action == Action::Skip {
            // Al suo commit l'utente rinuncia.
            words.retain(|word| word != "MINE-COMMITTED");
        }
        let mut troubled = Troubled::new(&bench, words);
        let faults = Faults::at(self.step, self.after, troubled.fault(self.trouble));
        let action = self.scene.action.perform(&bench, self.scene);
        let answer = faults.during(action).await;
        if !faults.has_happened() {
            // Chi legge più cose insieme non le legge sempre nello stesso ordine.
            return Vec::new();
        }
        troubled.is_over();
        if let Some(Ok(answer)) = &answer {
            troubled.is_told_about_commits(answer);
        }
        let bench = if answer.is_none() {
            bench.restarted().await
        } else {
            bench
        };
        tell(&bench, "after", &answer);
        let mut problems = Vec::new();
        let now = State::of(&bench).await;
        let is_known = now.is_waiting() || now.is_like(&before) || now.is_like(&self.complete);
        let is_told = match &answer {
            Some(Err(code)) => *code == ErrorCode::LocalChangesStashed,
            Some(Ok(answer)) => answer["isWorkStashed"] == true,
            None => false,
        };
        if !is_known && !is_told && !self.trouble.changes_files() {
            let (lacks, has) = now.unlike(&self.complete);
            problems.push(format!(
                "halfway WITHOUT SAYING IT ({answer:?}): lacks {lacks:?}, has {has:?}"
            ));
        }
        problems.extend(troubled.lost(&bench).map(|lost| format!("at once: {lost}")));
        let is_done = matches!(&answer, Some(Ok(answer)) if answer["kind"] == "done");
        if is_done && self.reaction == Reaction::GivesUp {
            // Può non essere possibile, ma non deve sparire nulla.
            let undone = bench.try_call("undo.last", json!({})).await;
            tell(&bench, "undone", &undone);
            problems.extend(troubled.lost(&bench).map(|lost| format!("undoing: {lost}")));
        }
        let followed = self.follow(&bench, &troubled).await;
        tell(&bench, "followed", &followed);
        problems.extend(followed.err());
        if !self.trouble.changes_files() {
            // Se a dare fastidio era un file, un altro pull lo troverebbe d'intralcio.
            problems.extend(self.pull_again(&bench).await);
            tell(&bench, "pulled again", &());
        }
        problems.extend(troubled.lost(&bench).map(|lost| format!("at last: {lost}")));
        problems
    }
}

impl Interruption {
    /// Ciò che farebbe l'utente leggendo l'interfaccia, finché non resta nulla in sospeso.
    async fn follow(&self, bench: &Bench, troubled: &Troubled) -> Result<(), String> {
        let mut can_go_on = true;
        for _ in 0..8 {
            let status = bench.status().await;
            let has_conflicts = !status["conflicted"].as_array().unwrap().is_empty();
            let actions: &[Action] = match (status["paused"].is_null(), self.reaction) {
                (true, _) if has_conflicts => &[Action::KeepMine],
                (true, _) => &[],
                (false, Reaction::GivesUp) => &[Action::GiveUp],
                // Non resta nulla da registrare, o è già a metà di un abbandono: lo dice, e si può solo rinunciare.
                (false, Reaction::GoesOn) if !can_go_on => &[Action::GiveUp],
                (false, Reaction::GoesOn) => &[Action::KeepMine, Action::GoOn],
            };
            for action in actions {
                if *action == Action::KeepMine {
                    join_by_hand(bench).await;
                }
                let done = action.perform(bench, self.scene).await;
                if done == Err(ErrorCode::OperationHalfAbandoned) {
                    can_go_on = false;
                    break;
                }
                let done = done.map_err(|code| format!("{action:?} is not possible: {code:?}"))?;
                troubled.is_told_about_commits(&done);
                can_go_on = done["kind"] != "unchanged";
                if done["kind"] == "blocked" {
                    // L'interfaccia li elenca, e propone di metterli in stage.
                    bench
                        .call("stage.files", json!({ "files": done["files"] }))
                        .await;
                }
            }
            if !actions.is_empty() {
                continue;
            }
            let left = bench.left_behind().await;
            if left.is_null() {
                return Ok(());
            }
            let taken = bench.try_call("stash.pop", left.clone()).await;
            let taken = taken.map_err(|code| format!("cannot be taken back: {code:?}"))?;
            if taken["kind"] == "blocked" {
                // L'utente sa quali file sono d'intralcio, e lascia le modifiche fra gli stash.
                bench.call("waiting.forget", left).await;
            }
        }
        Err("there is always something left to do".to_owned())
    }

    /// Con il repository si deve poter continuare a lavorare.
    async fn pull_again(&self, bench: &Bench) -> Option<String> {
        let mut answer = Action::Pull.perform(bench, self.scene).await;
        for _ in 0..4 {
            match &answer {
                Err(code) => return Some(format!("cannot pull any more: {code:?}")),
                Ok(answer) if answer["kind"] == "conflicts" => {}
                Ok(_) => break,
            }
            if let Err(code) = Action::KeepMine.perform(bench, self.scene).await {
                return Some(format!("cannot choose any more: {code:?}"));
            }
            answer = Action::GoOn.perform(bench, self.scene).await;
        }
        let has_chosen = self.scene.theirs.0 == SAME_LINES.0;
        (!has_chosen && takes_away_theirs(bench))
            .then(|| "my changes TAKE AWAY the work of the colleague".to_owned())
    }
}

/// Chi ha scritto in un file in conflitto non sceglie una delle due versioni: sparirebbe ciò che ha scritto.
async fn join_by_hand(bench: &Bench) {
    let status = bench.status().await;
    for file in status["conflicted"].as_array().unwrap() {
        let name = file["path"].as_str().unwrap();
        let text = bench.text(name).unwrap_or_default();
        if text.contains("MINE-MEANWHILE") {
            bench.test.write(name, &both_versions(&text));
            let resolved = json!({ "path": name });
            bench.call("conflict.resolve", resolved).await;
        }
    }
}

/// Ogni guasto a ogni passo di ogni scena, o solo di quella che si chiama `SCENE`. Con `BOTH=1` anche con ogni
/// reazione: se no un passo in più o in meno le scambia, e un caso mai provato può restare nascosto a lungo.
fn every_interruption() -> Vec<Interruption> {
    let runtime = Runtime::new().unwrap();
    let mut all = Vec::new();
    let only = env::var("SCENE").ok();
    let is_chosen = |scene: &&Scene| only.as_ref().is_none_or(|only| only == scene.name);
    let has_both = env::var("BOTH").is_ok();
    for scene in SCENES.iter().filter(is_chosen) {
        let start = Arc::new(scene.prepared());
        let steps = Faults::default();
        let (untouched, complete) = runtime.block_on(async {
            let untouched = State::of(&Bench::trusting(start.duplicate()).await).await;
            let bench = scene.reached(&start).await;
            let action = scene.action.perform(&bench, scene);
            steps.during(action).await.unwrap().unwrap();
            (Arc::new(untouched), Arc::new(State::of(&bench).await))
        });
        assert!(!steps.reached(Step::Changing).is_empty(), "{}", scene.name);
        for step in [Step::Changing, Step::Writing, Step::Reading] {
            println!("STEPS {}, {step:?}: {:?}", scene.name, steps.reached(step));
        }
        for step in [Step::Changing, Step::Writing, Step::Reading] {
            for (after, command) in steps.reached(step).into_iter().enumerate() {
                for (kind, trouble) in Trouble::at(step).iter().enumerate() {
                    let was_once_lost = ONCE_LOST.contains(&(scene.name, command, *trouble));
                    let usual = Reaction::usual_at(after + kind);
                    let reactions = [Reaction::GivesUp, Reaction::GoesOn].into_iter();
                    let is_tried = |it: &Reaction| has_both || was_once_lost || *it == usual;
                    let reactions = reactions.filter(is_tried);
                    all.extend(reactions.map(|reaction| Interruption {
                        scene,
                        start: Arc::clone(&start),
                        untouched: Arc::clone(&untouched),
                        complete: Arc::clone(&complete),
                        trouble: *trouble,
                        step,
                        after,
                        command,
                        reaction,
                        was_once_lost,
                    }));
                }
            }
        }
    }
    all
}

#[test]
fn something_goes_wrong_at_some_steps() {
    let interruptions = every_interruption().into_iter().enumerate();
    let chosen = interruptions.filter(|(index, it)| index % 499 == 0 || it.was_once_lost);
    try_out(chosen.map(|(_, it)| it).collect(), 2);
}

#[test]
#[ignore = "every step of every operation takes minutes: before a release"]
fn something_goes_wrong_at_every_step() {
    try_out_everything(every_interruption());
}
