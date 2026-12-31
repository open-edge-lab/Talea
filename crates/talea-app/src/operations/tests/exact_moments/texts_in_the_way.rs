//! Talea sostituisce un file in conflitto proprio mentre qualcun altro ci scrive, o lo registra. Un testo dell'utente si
//! deve sempre ritrovare da qualche parte.

use std::ffi::OsString;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Faults, Step};
use talea_testkit::{TestRepository, link_folder};

use super::Moment;
use super::pending_choices::{BY_HAND, NAME, ready};
use crate::operations::tests::bench::Bench;
use crate::operations::tests::pulling::choosing::{choice, clash};

/// Lo stage è di un altro programma, ma è ancora vuoto come sarebbe il nostro: per un istante quello vede il file nuovo,
/// lo registra in un commit, e a volte ci scrive. Il testo scritto a mano torna subito al suo posto. Se non ci riesce
/// finisce nel cestino, e l'utente lo sa.
#[tokio::test]
async fn a_text_written_by_hand_always_has_a_place() {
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
            let trashed = bench.test.parent().join("trash/README.replaced.md");
            let context = format!("{operation}, rewritten: {is_rewritten}, {outcome:?}");
            if is_rewritten {
                assert_eq!(outcome, Err(ErrorCode::LocalChangesTrashed), "{context}");
                assert_eq!(bench.text(NAME).as_deref(), Some("tidy\n"), "{context}");
                assert_eq!(std::fs::read_to_string(trashed).unwrap(), BY_HAND);
            } else {
                assert_eq!(outcome, Err(ErrorCode::FilesChanged), "{context}");
                assert_eq!(bench.text(NAME).as_deref(), Some(BY_HAND), "{context}");
                assert!(!trashed.exists(), "{context}");
            }
        }
    }
}

/// Un editor tiene aperto il file, e ci scrive quando Talea lo ha già sostituito: è come se lo salvasse adesso.
#[tokio::test]
async fn an_editor_can_write_in_the_file_that_was_replaced() {
    for operation in ["conflict.choose", "conflict.write"] {
        let (bench, input) = ready(operation).await;
        let place = bench.test.work_tree().join(NAME);
        let mut open = File::options().append(true).open(place).unwrap();
        let writing = Fault::Meanwhile(Box::new(move || open.write_all(b"and more\\n").unwrap()));
        let changing = Moment {
            operation,
            input,
            step: Step::Changing,
            // Lo stage è già cambiato, e git riguarda i file.
            find: |_| None,
        };
        let outcome = changing.at(1, &bench, writing).await;
        assert_eq!(outcome, Ok(Value::Null), "{operation}");
        let text = format!("{BY_HAND}and more\\n");
        assert_eq!(bench.text(NAME), Some(text.clone()), "{operation}");
        let staged = bench.test.git(&["ls-files", "--stage", NAME]);
        assert_eq!(staged.lines().count(), 1, "{operation}");
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.text(NAME), Some(text), "{operation}");
        let staged = bench.test.git(&["ls-files", "--stage", NAME]);
        assert_eq!(staged.lines().count(), 3, "{operation}");
    }
}

/// Dove dovrebbe andare il file c'è una cartella con altro dentro o, su Windows, una giunzione: git non la registra, e
/// annullando non tornerebbe.
#[tokio::test]
async fn what_leads_elsewhere_is_not_removed() {
    for is_junction in [false, true] {
        if is_junction && !cfg!(windows) {
            continue;
        }
        let (bench, input) = ready("conflict.choose").await;
        let elsewhere = folder_of_others(&bench);
        let place = bench.test.work_tree().join(NAME);
        std::fs::remove_file(&place).unwrap();
        if is_junction {
            link_folder(&elsewhere, &place);
        } else {
            std::fs::rename(&elsewhere, &place).unwrap();
        }
        let outcome = bench.try_call("conflict.choose", input).await;
        assert!(outcome.is_err(), "junction: {is_junction}, {outcome:?}");
        assert!(place.join("theirs.txt").exists(), "junction: {is_junction}");
        let staged = bench.test.git(&["ls-files", "--stage", NAME]);
        assert_eq!(staged.lines().count(), 3, "junction: {is_junction}");
    }
}

/// Altrove un collegamento è un file come gli altri: si sostituisce lui, mai ciò a cui porta, e annullando torna.
#[cfg(unix)]
#[tokio::test]
async fn a_link_is_replaced_and_comes_back() {
    let (bench, input) = ready("conflict.choose").await;
    let elsewhere = folder_of_others(&bench);
    let place = bench.test.work_tree().join(NAME);
    std::fs::remove_file(&place).unwrap();
    link_folder(&elsewhere, &place);
    bench.call("conflict.choose", input).await;
    assert!(place.symlink_metadata().unwrap().is_file());
    assert!(elsewhere.join("theirs.txt").exists());
    bench.call("undo.last", json!({})).await;
    assert_eq!(std::fs::read_link(&place).unwrap(), elsewhere);
    assert!(elsewhere.join("theirs.txt").exists());
    let staged = bench.test.git(&["ls-files", "--stage", NAME]);
    assert_eq!(staged.lines().count(), 3);
}

/// Una cartella fuori dal progetto, con dentro un file di qualcun altro.
fn folder_of_others(bench: &Bench) -> PathBuf {
    let folder = bench.test.parent().join("elsewhere");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("theirs.txt"), "theirs\n").unwrap();
    folder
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

/// Lo stage è già cambiato, e il file eliminato non deve più tornare: sembrerebbe nuovo. Ciò che conteneva può averlo
/// scritto l'utente, e un'altra Talea non sa come annullare la scelta.
#[tokio::test]
async fn a_file_deleted_by_a_choice_does_not_come_back() {
    let mut bench = Bench::new(with_removal()).await;
    bench.test.write(NAME, BY_HAND);
    let choosing = bench.try_call("conflict.choose", json!({ "path": NAME, "side": "theirs" }));
    let closing = Faults::at(Step::Changing, 1, Fault::Close);
    assert_eq!(closing.during(choosing).await, None);
    assert_eq!(bench.test.git(&["ls-files", "--stage", NAME]), "");
    bench.restart().await;
    assert_eq!(bench.text(NAME), None);
    let trashed = bench.test.parent().join("trash/README.replaced.md");
    assert_eq!(std::fs::read_to_string(trashed).unwrap(), BY_HAND);
    let status = bench.call("repo.status", json!({})).await;
    assert_eq!(status["untracked"], json!([]));
}

/// Unione in cui l'altra parte ha eliminato il file.
fn with_removal() -> TestRepository {
    let test = TestRepository::with_commit();
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.git(&["rm", "--quiet", NAME]);
    test.git(&["commit", "--quiet", "--message", "Remove"]);
    test.git(&["switch", "--quiet", "main"]);
    test.write(NAME, "changed\n");
    test.commit("Change");
    test.git_expecting_failure(&["merge", "topic"]);
    test
}
