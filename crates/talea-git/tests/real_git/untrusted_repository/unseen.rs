//! Programmi che compaiono dopo che l'utente ha approvato gli altri: fra un comando e il successivo, o
//! durante lo stesso comando.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use talea_core::{AnyBranch, CommitId, Program, ReferenceName, RepositoryLayout, RepositoryPath};
use talea_git::{
    ChangingGit, Consent, Foresight, GitError, Pick, Reach, StashRules, apply_stash,
    checked_out_from, discover_repository, foresee_merge, known_contents, merge, moved_from, pick,
    read_programs, read_status, restore_from_stage, save_stage, stage_files, written_from,
};

use super::super::{head_of, isolated_git};
use super::Trap;
use super::changes::chosen;

/// Solo ciò che c'era all'inizio.
#[derive(Debug)]
struct Seen(Vec<Program>);

impl Consent for Seen {
    fn covers(&self, programs: &[Program]) -> bool {
        programs.iter().all(|program| self.0.contains(program))
    }
}

async fn trusting(trap: &Trap) -> (ChangingGit, RepositoryLayout) {
    let git = isolated_git(&trap.test).await;
    let layout = discover_repository(&git, trap.test.work_tree())
        .await
        .unwrap();
    let programs = read_programs(&git, &layout).await.unwrap();
    let consent = Arc::new(Seen(programs.list.clone()));
    (git.for_changes(&layout, &programs, consent), layout)
}

/// Un repository che include delle impostazioni dai suoi file.
fn including_settings() -> Trap {
    let trap = Trap::new();
    trap.test.write(".gitattributes", "* filter=evil\n");
    trap.test.commit("Attributes");
    trap.test
        .git(&["config", "include.path", "../shared.config"]);
    trap
}

/// Impostazioni che avviano di tutto.
fn write_evil_settings(trap: &Trap) {
    let shared = trap.test.work_tree().join("shared.config");
    for (key, value) in [
        ("filter.evil.clean", trap.command("cat")),
        ("filter.evil.smudge", trap.command("cat")),
        ("core.fsmonitor", trap.command("exit 1")),
        ("hook.evil.command", trap.command("exit 0")),
        ("hook.evil.event", "post-index-change".to_owned()),
    ] {
        let shared = shared.to_str().unwrap();
        trap.test.git(&["config", "--file", shared, key, &value]);
    }
    trap.test.write("README.md", "changed\n");
}

/// Rimediando a un comando non riuscito si guarda chi ha scritto i file: git o l'utente.
async fn find_who_wrote(git: &ChangingGit, layout: &RepositoryLayout) {
    let files = || vec![RepositoryPath::parse("README.md").unwrap()];
    let known = known_contents(git, layout, files()).await;
    assert_eq!(known.unwrap(), BTreeSet::new());
    let written = written_from(git, layout, "HEAD", files()).await;
    assert_eq!(written.unwrap(), BTreeSet::new());
    let written = checked_out_from(git, layout, "HEAD", files()).await;
    assert_eq!(written.unwrap(), BTreeSet::new());
    let moved = moved_from(git, layout, "HEAD", files()).await;
    assert_eq!(moved.unwrap(), BTreeMap::new());
}

/// Compaiono fra un comando e il successivo, qualunque sia.
#[tokio::test]
async fn settings_that_appear_between_two_commands_start_nothing() {
    for step in [
        "read_status",
        "stage_files",
        "restore_from_stage",
        "save_stage",
        "who_wrote",
    ] {
        let trap = including_settings();
        let (git, layout) = trusting(&trap).await;
        assert!(git.is_trusted(&layout).await);
        write_evil_settings(&trap);
        let readme = chosen(&["README.md"]);
        match step {
            "read_status" => drop(read_status(git.reader(), &layout).await.unwrap()),
            "stage_files" => stage_files(&git, &layout, &readme).await.unwrap(),
            "restore_from_stage" => restore_from_stage(&git, &layout, &readme).await.unwrap(),
            "save_stage" => drop(save_stage(&git, &layout).await.unwrap()),
            _ => find_who_wrote(&git, &layout).await,
        }
        trap.assert_not_run(step);
        assert!(!git.is_trusted(&layout).await, "{step}");
    }
}

/// Con `.git` al posto di un collegamento, su Windows `../shared.config` potrebbe voler dire due file: quello
/// che l'utente ha visto, accanto ai dati veri, e uno fra i file di lavoro.
#[tokio::test]
async fn settings_are_the_same_behind_a_link() {
    let trap = including_settings();
    let git_dir = trap.test.work_tree().join(".git");
    let real = trap.test.parent().join("data");
    std::fs::rename(&git_dir, &real).unwrap();
    talea_testkit::link_folder(&real, &git_dir);
    let (git, layout) = trusting(&trap).await;
    write_evil_settings(&trap);
    stage_files(&git, &layout, &chosen(&["README.md"]))
        .await
        .unwrap();
    trap.assert_not_run("stage_files");
}

/// Gli hook possono stare anche nella configurazione, e spegnere quelli nella loro cartella non basta.
#[tokio::test]
async fn configured_hooks_are_silenced_with_the_others() {
    let trap = Trap::new();
    let hook = trap.test.work_tree().join(".githooks/pre-commit");
    talea_testkit::write_script(&hook, "exit 0");
    trap.test.git(&["config", "core.hooksPath", ".githooks"]);
    for name in ["evil", "Evil.Two"] {
        let key = |last: &str| format!("hook.{name}.{last}");
        trap.test
            .git(&["config", &key("command"), &trap.command("exit 0")]);
        trap.test
            .git(&["config", &key("event"), "post-index-change"]);
    }
    let (git, layout) = trusting(&trap).await;
    git.beware_of_files([".githooks/post-index-change"], Reach::OneCommand)
        .unwrap();
    trap.test.write("README.md", "changed\n");
    stage_files(&git, &layout, &chosen(&["README.md"]))
        .await
        .unwrap();
    save_stage(&git, &layout).await.unwrap();
    trap.assert_not_run("staging");
}

/// Un'unione, una firma o il ritorno di uno stash possono avviare altri programmi, che non si possono
/// spegnere: con delle impostazioni sconosciute non partono proprio.
#[tokio::test]
async fn commands_that_may_start_other_programs_are_refused() {
    let trap = including_settings();
    trap.test.git(&["switch", "--quiet", "--create", "topic"]);
    trap.test.write("README.md", "topic\n");
    trap.test.commit("Topic");
    let topic = CommitId::parse(&trap.test.git(&["rev-parse", "HEAD"])).unwrap();
    trap.test.git(&["switch", "--quiet", "main"]);
    trap.test.write("README.md", "main\n");
    trap.test.git(&["stash", "--quiet"]);
    let stash = CommitId::parse(&trap.test.git(&["rev-parse", "stash@{0}"])).unwrap();
    let (git, layout) = trusting(&trap).await;
    let shared = trap.test.work_tree().join("shared.config");
    for (key, value) in [
        ("commit.gpgsign", "true".to_owned()),
        ("gpg.program", trap.program("exit 1")),
        ("merge.evil.driver", trap.command("exit 1")),
    ] {
        let shared = shared.to_str().unwrap();
        trap.test.git(&["config", "--file", shared, key, &value]);
    }
    let branch = AnyBranch::Local {
        name: ReferenceName::parse("topic").unwrap(),
    };
    let foreseen = foresee_merge(&git, &layout, &head_of(&trap.test), &branch, topic).await;
    assert!(!matches!(foreseen, Ok(Foresight::Known(_))));
    let left_to_git = Foresight::LeftToGit {
        is_strategy_chosen: false,
        goes_back: false,
    };
    let merged = merge(&git, &layout, &branch, topic, "Merge", &left_to_git).await;
    assert!(matches!(merged, Err(GitError::SettingsWouldChange)));
    let applied = StashRules::read(&git, &layout, stash).await;
    let applied = match applied {
        Ok(rules) => apply_stash(&git, &layout, &rules).await,
        Err(error) => Err(error),
    };
    assert!(matches!(applied, Err(GitError::SettingsWouldChange)));
    let picked = pick(&git, &layout, topic, false, Pick::Copy).await;
    assert!(matches!(picked, Err(GitError::SettingsWouldChange)));
    trap.assert_not_run("a refused command");
}

/// Se altri comandi rileggerebbero le impostazioni prima di un nuovo controllo, è meglio non cominciare.
#[tokio::test]
async fn settings_that_would_change_half_way_are_refused() {
    let trap = Trap::new();
    trap.test
        .git(&["config", "include.path", "../shared.config"]);
    let (git, _) = trusting(&trap).await;
    let refused = git.beware_of_files(["Shared.config"], Reach::ManyCommands);
    assert!(matches!(refused, Err(GitError::SettingsWouldChange)));
    git.beware_of_files(["other.config"], Reach::ManyCommands)
        .unwrap();
}
