//! Talea sostituisce un file in conflitto proprio mentre qualcun altro ci scrive, o lo registra. Un testo dell'utente si
//! deve sempre ritrovare da qualche parte.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::json;
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Step};

use super::Moment;
use super::pending_choices::{BY_HAND, NAME, ready};
use crate::operations::tests::bench::Bench;
use crate::operations::tests::pulling::choosing::{choice, clash};

/// Lo stage è di un altro programma, ma è ancora vuoto come sarebbe il nostro: Talea scrive il file nuovo, e quello lo
/// registra in un commit. Il testo scritto a mano non può più tornare: finisce nel cestino, e l'utente lo sa.
#[tokio::test]
async fn a_text_that_cannot_go_back_is_in_the_trash() {
    for operation in ["conflict.choose", "conflict.write"] {
        for is_rewritten in [false, true] {
            let (bench, input) = ready(operation).await;
            let commit = OtherCommit::of(&bench, is_rewritten);
            let changing = Moment {
                operation,
                input,
                step: Step::Changing,
                find: |_| None,
            };
            let beginning = Fault::Meanwhile(Box::new(move || commit.begin()));
            let outcome = changing.at(0, &bench, beginning).await;
            let context = format!("{operation}, rewritten: {is_rewritten}, {outcome:?}");
            assert_eq!(outcome, Err(ErrorCode::LocalChangesTrashed), "{context}");
            let committed = bench.test.git(&["show", "HEAD:README.md"]) + "\n";
            assert_ne!(committed, BY_HAND, "{context}");
            assert_eq!(bench.text(NAME), Some(committed), "{context}");
            let trashed = bench.test.parent().join("trash/README.replaced.md");
            let trashed = std::fs::read_to_string(trashed).unwrap();
            assert_eq!(trashed, BY_HAND, "{context}");
        }
    }
}

/// Un altro programma si prende lo stage, aspetta che nella cartella arrivi un file nuovo e conclude l'unione con quello.
struct OtherCommit {
    folder: PathBuf,
    variables: Vec<(&'static str, OsString)>,
    /// Vero se prima ci scrive anche lui, come fa chi sistema i file.
    is_rewritten: bool,
}

impl OtherCommit {
    fn of(bench: &Bench, is_rewritten: bool) -> Self {
        Self {
            folder: bench.test.work_tree().to_owned(),
            variables: bench.test.variables(),
            is_rewritten,
        }
    }

    fn begin(self) {
        std::fs::write(self.folder.join(".git/index.lock"), "").unwrap();
        std::thread::spawn(move || self.conclude());
    }

    fn conclude(self) {
        let file = self.folder.join(NAME);
        let start = Instant::now();
        let is_new = |text: String| !text.is_empty() && text != BY_HAND;
        while !std::fs::read_to_string(&file).is_ok_and(is_new) {
            assert!(start.elapsed() < Duration::from_secs(30), "no new file");
            std::thread::sleep(Duration::from_millis(1));
        }
        if self.is_rewritten {
            std::fs::write(&file, "tidy\n").unwrap();
        }
        let git = self.folder.join(".git");
        std::fs::copy(git.join("index"), git.join("next")).unwrap();
        self.git(&["add", NAME]);
        let tree = self.git(&["write-tree"]);
        let parents = ["-p", "HEAD", "-p", "MERGE_HEAD", "-m", "Elsewhere"];
        let commit = self.git(&[&["commit-tree", &tree], &parents[..]].concat());
        self.git(&["update-ref", "HEAD", &commit]);
        std::fs::remove_file(git.join("MERGE_HEAD")).unwrap();
        std::fs::rename(git.join("next"), git.join("index")).unwrap();
        std::fs::remove_file(git.join("index.lock")).unwrap();
    }

    /// Con uno stage a parte, finché non prende il posto di quello vero.
    fn git(&self, arguments: &[&str]) -> String {
        let mut git = Command::new("git");
        git.args(arguments).current_dir(&self.folder);
        git.envs(self.variables.clone());
        let stage = self.folder.join(".git/next");
        let output = git.env("GIT_INDEX_FILE", stage).output().unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }
}

/// Le mie modifiche tornano dopo un pull, e scelgo una versione. Un editor salva il file un attimo dopo che Talea ci ha
/// scritto: rinunciando, ciò che contiene si deve ritrovare.
#[tokio::test]
async fn a_text_saved_right_after_a_choice_is_kept() {
    const TYPED: &str = "typed just now\n";
    const FILE: &str = "shared.txt";
    let ready = async || {
        let team = clash(false).await;
        assert_eq!(team.pull("merge").await["kind"], "conflicts");
        team
    };
    let moment = || Moment {
        operation: "conflict.choose",
        input: choice(FILE, "theirs"),
        step: Step::Reading,
        find: |names| Some(names.len()),
    };
    let twin = ready().await;
    let steps = moment().position(&twin.bench).await;
    // Gli ultimi, quando il file è già quello scelto.
    for position in steps - 6..steps {
        let team = ready().await;
        let bench = &team.bench;
        let file = bench.test.work_tree().join(FILE);
        let saving = Fault::Meanwhile(Box::new(move || std::fs::write(file, TYPED).unwrap()));
        let outcome = moment().at(position, bench, saving).await;
        let context = format!("{position} of {steps}: {outcome:?}");
        assert_eq!(bench.text(FILE).as_deref(), Some(TYPED), "{context}");
        bench.call("paused.abort", json!({})).await;
        let kept: Vec<_> = (0..bench.stashes())
            .map(|number| {
                bench
                    .test
                    .git(&["show", &format!("stash@{{{number}}}:{FILE}")])
            })
            .collect();
        assert!(
            kept.iter().any(|text| text == TYPED.trim_end()),
            "{context}: {kept:?}"
        );
    }
}
