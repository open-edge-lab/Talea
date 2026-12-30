//! Il mio lavoro e quello di un collega, sullo stesso branch. Il remoto è una cartella accanto: copiando tutto si
//! riparte da capo senza rifarlo.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::shapes::{Change, write_base};

/// Com'è il mio branch rispetto a quello remoto, e come si riceve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// Non ho commit miei: il branch avanza.
    Behind,
    /// Ne ho uno: nasce un commit di unione.
    Merged,
    /// Ne ho uno, che passa dopo quello del collega.
    Rebased,
    /// Il collega ha riscritto un commit che avevo già ricevuto.
    Rewritten,
    /// Il mio commit cambia le stesse righe del suo.
    MergedClashing,
    RebasedClashing,
}

impl Relation {
    pub const ALL: [Self; 6] = [
        Self::Behind,
        Self::Merged,
        Self::Rebased,
        Self::Rewritten,
        Self::MergedClashing,
        Self::RebasedClashing,
    ];

    pub fn operation(self) -> &'static str {
        match self {
            Self::Behind | Self::Merged | Self::MergedClashing => "pull.merge",
            Self::Rebased | Self::Rewritten | Self::RebasedClashing => "pull.rebase",
        }
    }

    /// Dei commit che il collega ha tolto Talea chiede, se non li ha mai visti nel remoto: qui l'utente ha già
    /// risposto.
    pub fn input(self, test: &TestRepository) -> Value {
        match self {
            Self::Rewritten => json!({ "withdrawn": test.git(&["rev-parse", "HEAD~1"]) }),
            _ => json!({}),
        }
    }

    fn clashes(self) -> bool {
        matches!(self, Self::MergedClashing | Self::RebasedClashing)
    }
}

#[derive(Clone, Copy)]
pub struct Encounter {
    pub mine: Change,
    pub theirs: Change,
    pub relation: Relation,
}

impl Encounter {
    /// Vero se lo stesso file è cambiato da entrambe le parti, e git ne può unire le righe: scegliendo una versione,
    /// ciò che non si scontra deve restare.
    pub fn joins_by_line(&self) -> bool {
        let mine = [
            "changed",
            "staged",
            "staged then changed",
            "changed in two places",
        ];
        mine.contains(&self.mine.0) && self.theirs.0.starts_with("same lines")
    }

    pub fn name(&self) -> String {
        let (mine, theirs, relation) = (self.mine.0, self.theirs.0, self.relation);
        format!("mine {mine} / theirs {theirs} / {relation:?}")
    }

    /// Il collega ha già inviato il suo commit, e io ho il mio lavoro in corso.
    pub fn prepared(&self) -> TestRepository {
        let Self {
            mine,
            theirs,
            relation,
        } = *self;
        let test = TestRepository::with_commit();
        let git = |arguments: &[&str]| test.git(arguments);
        write_base(&test);
        test.commit("Base");
        git(&["switch", "--quiet", "--create", "theirs"]);
        if relation == Relation::Rewritten {
            test.write("early.txt", "early\n");
            test.commit("Early");
        }
        git(&["clone", "--quiet", "--bare", ".", "../team.git"]);
        git(&["remote", "add", "origin", "../team.git"]);
        git(&["push", "--quiet", "origin", "theirs:main"]);
        git(&["switch", "--quiet", "main"]);
        git(&["merge", "--quiet", "--ff-only", "theirs"]);
        git(&["branch", "--quiet", "--set-upstream-to=origin/main"]);
        git(&["switch", "--quiet", "theirs"]);
        if relation == Relation::Rewritten {
            git(&["reset", "--quiet", "--hard", "HEAD~1"]);
        }
        (theirs.1)(&test);
        if relation.clashes() {
            test.write("clash.txt", "THEIRS\n");
        }
        git(&["add", "--all", "--force"]);
        git(&["commit", "--quiet", "--message", "Theirs"]);
        git(&["push", "--quiet", "--force", "origin", "theirs:main"]);
        git(&["switch", "--quiet", "main"]);
        git(&["branch", "--quiet", "-D", "theirs"]);
        if relation != Relation::Behind {
            let name = if relation.clashes() {
                "clash.txt"
            } else {
                "main.txt"
            };
            test.write(name, "MINE-COMMITTED\n");
            test.commit("Mine");
        }
        (mine.1)(&test);
        test
    }
}
