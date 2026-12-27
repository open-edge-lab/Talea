//! Un'operazione a cui qualcosa va storto, in ognuno dei suoi passi: Talea si chiude, un comando non riesce, l'utente scrive
//! proprio in quel momento. Poi si fa ciò che propone l'interfaccia, e non deve mancare nulla.

use std::sync::Arc;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::faults::{Faults, Step};
use talea_testkit::TestRepository;
use tokio::runtime::Runtime;

use super::encounter::{Encounter, Relation};
use super::many::{Case, try_out, try_out_everything};
use super::shapes::{Change, MY_WORK, OTHER_LINES, SAME_LINES};
use super::state::State;
use super::trial::{Author, choose_everywhere, takes_away_theirs};
use super::troubles::{Trouble, Troubled};
use crate::operations::tests::bench::Bench;

/// Ciò che fa l'utente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Pull,
    /// In ogni file in conflitto tiene la sua versione.
    KeepMine,
    GoOn,
    GiveUp,
    Undo,
}

/// Un momento in cui qualcosa può andare storto.
struct Scene {
    name: &'static str,
    theirs: Change,
    relation: Relation,
    /// Ciò che è già stato fatto, senza intoppi.
    before: &'static [Action],
    action: Action,
}

const fn pull(name: &'static str, theirs: Change, relation: Relation) -> Scene {
    Scene {
        name,
        theirs,
        relation,
        before: &[],
        action: Action::Pull,
    }
}

const SCENES: &[Scene] = &[
    pull("advancing", OTHER_LINES, Relation::Behind),
    pull("merging", OTHER_LINES, Relation::Merged),
    pull("rebasing", OTHER_LINES, Relation::Rebased),
    pull("after a rewrite", OTHER_LINES, Relation::Rewritten),
    pull("onto my lines", SAME_LINES, Relation::Behind),
    pull("commits that clash", SAME_LINES, Relation::MergedClashing),
    pull("replays that clash", SAME_LINES, Relation::RebasedClashing),
    Scene {
        name: "going on with a merge",
        theirs: OTHER_LINES,
        relation: Relation::MergedClashing,
        before: &[Action::Pull, Action::KeepMine],
        action: Action::GoOn,
    },
    Scene {
        name: "going on with a merge onto my lines",
        theirs: SAME_LINES,
        relation: Relation::MergedClashing,
        before: &[Action::Pull, Action::KeepMine],
        action: Action::GoOn,
    },
    Scene {
        name: "going on with a rebase",
        theirs: OTHER_LINES,
        relation: Relation::RebasedClashing,
        before: &[Action::Pull, Action::KeepMine],
        action: Action::GoOn,
    },
    Scene {
        name: "giving up a merge",
        theirs: OTHER_LINES,
        relation: Relation::MergedClashing,
        before: &[Action::Pull, Action::KeepMine],
        action: Action::GiveUp,
    },
    Scene {
        name: "having chosen among my changes",
        theirs: SAME_LINES,
        relation: Relation::Behind,
        before: &[Action::Pull, Action::KeepMine],
        action: Action::GoOn,
    },
    Scene {
        name: "giving up the choice",
        theirs: SAME_LINES,
        relation: Relation::Merged,
        before: &[Action::Pull, Action::KeepMine],
        action: Action::GiveUp,
    },
    Scene {
        name: "undoing",
        theirs: OTHER_LINES,
        relation: Relation::Merged,
        before: &[Action::Pull],
        action: Action::Undo,
    },
    Scene {
        name: "undoing after a choice",
        theirs: SAME_LINES,
        relation: Relation::Behind,
        before: &[Action::Pull, Action::KeepMine, Action::GoOn],
        action: Action::Undo,
    },
];

impl Action {
    async fn perform(self, bench: &Bench, scene: &Scene) -> Result<Value, ErrorCode> {
        let operation = match self {
            Self::KeepMine => return choose_everywhere(bench, Author::Me).await,
            Self::Pull => scene.relation.operation(),
            Self::GoOn => "paused.continue",
            Self::GiveUp => "paused.abort",
            Self::Undo => "undo.last",
        };
        bench.try_call(operation, json!({})).await
    }
}

impl Scene {
    fn prepared(&self) -> TestRepository {
        let encounter = Encounter {
            mine: MY_WORK,
            theirs: self.theirs,
            relation: self.relation,
        };
        encounter.prepared()
    }

    /// Il momento prima, in una copia tutta sua.
    async fn reached(&self, start: &TestRepository) -> Bench {
        let bench = Bench::new(start.duplicate()).await;
        for action in self.before {
            action.perform(&bench, self).await.unwrap();
        }
        bench
    }
}

/// Che cosa fa l'utente se dopo resta un'operazione in pausa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reaction {
    GivesUp,
    GoesOn,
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
        let mut troubled = Troubled::new(&bench, self.untouched.words());
        let faults = Faults::at(self.step, self.after, troubled.fault(self.trouble));
        let action = self.scene.action.perform(&bench, self.scene);
        let answer = faults.during(action).await;
        if !faults.has_happened() {
            // Chi legge più cose insieme non le legge sempre nello stesso ordine.
            return Vec::new();
        }
        troubled.is_over();
        let bench = if answer.is_none() {
            bench.restarted().await
        } else {
            bench
        };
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
        let followed = self.follow(&bench).await;
        problems.extend(followed.err());
        problems.extend(troubled.lost(&bench).map(|lost| format!("later: {lost}")));
        problems.extend(self.pull_again(&bench).await);
        problems.extend(troubled.lost(&bench).map(|lost| format!("at last: {lost}")));
        problems
    }
}

impl Interruption {
    /// Ciò che farebbe l'utente leggendo l'interfaccia, finché non resta nulla in sospeso.
    async fn follow(&self, bench: &Bench) -> Result<(), String> {
        for _ in 0..8 {
            let status = bench.status().await;
            let has_conflicts = !status["conflicted"].as_array().unwrap().is_empty();
            let actions: &[Action] = match (status["paused"].is_null(), self.reaction) {
                (true, _) if has_conflicts => &[Action::KeepMine],
                (true, _) => &[],
                (false, Reaction::GivesUp) => &[Action::GiveUp],
                (false, Reaction::GoesOn) => &[Action::KeepMine, Action::GoOn],
            };
            for action in actions {
                let done = action.perform(bench, self.scene).await;
                done.map_err(|code| format!("{action:?} is not possible: {code:?}"))?;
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

/// Ogni guasto a ogni passo di ogni scena.
fn every_interruption() -> Vec<Interruption> {
    let runtime = Runtime::new().unwrap();
    let mut all = Vec::new();
    for scene in SCENES {
        let start = Arc::new(scene.prepared());
        let steps = Faults::default();
        let (untouched, complete) = runtime.block_on(async {
            let untouched = State::of(&Bench::new(start.duplicate()).await).await;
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
                for trouble in Trouble::at(step) {
                    // Entrambe, per lo stesso passo, ma con guasti diversi.
                    let reaction = if all.len().is_multiple_of(2) {
                        Reaction::GivesUp
                    } else {
                        Reaction::GoesOn
                    };
                    all.push(Interruption {
                        scene,
                        start: Arc::clone(&start),
                        untouched: Arc::clone(&untouched),
                        complete: Arc::clone(&complete),
                        trouble: *trouble,
                        step,
                        after,
                        command,
                        reaction,
                    });
                }
            }
        }
    }
    all
}

#[test]
fn something_goes_wrong_at_some_steps() {
    let interruptions = every_interruption().into_iter().step_by(61);
    try_out(interruptions.collect(), 2);
}

#[test]
#[ignore = "every step of every operation takes minutes: before a release"]
fn something_goes_wrong_at_every_step() {
    try_out_everything(every_interruption());
}
