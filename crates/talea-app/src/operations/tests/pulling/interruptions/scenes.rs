//! I momenti in cui qualcosa può andare storto.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use crate::operations::tests::bench::Bench;
use crate::operations::tests::pulling::author::{Author, choose_everywhere};
use crate::operations::tests::pulling::encounter::{Encounter, Relation};
use crate::operations::tests::pulling::shapes::{Change, MY_WORK, OTHER_LINES, SAME_LINES};

/// Ciò che fa l'utente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Pull,
    /// In ogni file in conflitto tiene la sua versione.
    KeepMine,
    /// Tiene le righe di tutte e due, come nell'editor.
    KeepBoth,
    GoOn,
    GiveUp,
    /// Rinuncia al proprio commit su cui il rebase si è fermato.
    Skip,
    Undo,
}

/// Un momento in cui qualcosa può andare storto.
pub struct Scene {
    pub name: &'static str,
    pub theirs: Change,
    relation: Relation,
    /// Ciò che è già stato fatto, senza intoppi.
    before: &'static [Action],
    pub action: Action,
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

pub const SCENES: &[Scene] = &[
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
        name: "giving up a rebase",
        theirs: OTHER_LINES,
        relation: Relation::RebasedClashing,
        before: &[Action::Pull, Action::KeepMine],
        action: Action::GiveUp,
    },
    Scene {
        name: "skipping my commit",
        theirs: OTHER_LINES,
        relation: Relation::RebasedClashing,
        before: &[Action::Pull],
        action: Action::Skip,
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
    Scene {
        name: "composing in a merge",
        theirs: OTHER_LINES,
        relation: Relation::MergedClashing,
        before: &[Action::Pull],
        action: Action::KeepBoth,
    },
    Scene {
        name: "composing among my changes",
        theirs: SAME_LINES,
        relation: Relation::Behind,
        before: &[Action::Pull],
        action: Action::KeepBoth,
    },
    Scene {
        name: "going on with a composed rebase",
        theirs: OTHER_LINES,
        relation: Relation::RebasedClashing,
        before: &[Action::Pull, Action::KeepBoth],
        action: Action::GoOn,
    },
    Scene {
        name: "having composed among my changes",
        theirs: SAME_LINES,
        relation: Relation::Behind,
        before: &[Action::Pull, Action::KeepBoth],
        action: Action::GoOn,
    },
    Scene {
        name: "giving up a composed merge",
        theirs: OTHER_LINES,
        relation: Relation::MergedClashing,
        before: &[Action::Pull, Action::KeepBoth],
        action: Action::GiveUp,
    },
    Scene {
        name: "undoing a composition",
        theirs: SAME_LINES,
        relation: Relation::Behind,
        before: &[Action::Pull, Action::KeepBoth],
        action: Action::Undo,
    },
];

impl Action {
    pub async fn perform(self, bench: &Bench, scene: &Scene) -> Result<Value, ErrorCode> {
        let operation = match self {
            Self::KeepMine => return choose_everywhere(bench, Author::Me).await,
            Self::KeepBoth => return choose_everywhere(bench, Author::Both).await,
            Self::Pull => {
                let input = scene.relation.input(&bench.test);
                return bench.try_call(scene.relation.operation(), input).await;
            }
            Self::GoOn => "paused.continue",
            Self::GiveUp => "paused.abort",
            Self::Skip => "paused.skip",
            Self::Undo => "undo.last",
        };
        bench.try_call(operation, json!({})).await
    }
}

impl Scene {
    pub fn prepared(&self) -> TestRepository {
        let encounter = Encounter {
            mine: MY_WORK,
            theirs: self.theirs,
            relation: self.relation,
        };
        encounter.prepared()
    }

    /// Il momento prima, in una copia tutta sua.
    pub async fn reached(&self, start: &TestRepository) -> Bench {
        let bench = Bench::trusting(start.duplicate()).await;
        for action in self.before {
            action.perform(&bench, self).await.unwrap();
        }
        bench
    }
}
