//! Prove su processi veri.

use std::path::Path;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::{USUAL_OUTPUT_BYTES, run_change};
use crate::locate::{GitInstallation, SearchEnvironment};
use crate::process::{Bond, Console, ProcessError, ProcessLimits, ProcessOutput, ProcessRequest};

async fn run_script(
    script: &str,
    directory: &Path,
    time: Duration,
    interruption: &CancellationToken,
) -> Result<ProcessOutput, ProcessError> {
    let git = GitInstallation::find(&SearchEnvironment::from_process())
        .await
        .unwrap();
    let request = ProcessRequest {
        program: git.executable(),
        arguments: vec![
            "-c".into(),
            format!("alias.script=!{script}").into(),
            "script".into(),
        ],
        directory: Some(directory),
        set_variables: vec![("PATH".into(), git.path().to_owned())],
        removed_variables: &[],
        limits: ProcessLimits {
            time,
            stdout_bytes: u64::MAX,
        },
        console: Console::Hidden,
        bond: Bond::Loose,
        input: Vec::new(),
        gate: None,
        companion: None,
    };
    run_change(request, interruption, None).await
}

const PATIENT: Duration = Duration::from_secs(30);

/// Continua a scrivere finché qualcuno non lo ferma.
const ENDLESS: &str = "while true; do echo alive >> log; sleep 0.1; done";

async fn wait_for_file(folder: &Path, name: &str) {
    while !folder.join(name).exists() {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Un hook può lasciare acceso un programma, che eredita l'output e non lo chiude mai.
#[tokio::test]
async fn programs_left_running_are_neither_awaited_nor_closed() {
    let folder = tempfile::tempdir().unwrap();
    // Finisce solo quando la prova glielo permette: se git lo aspettasse, la chiamata scadrebbe.
    let script = "(while [ ! -e go ]; do sleep 0.1; done; touch survived) & \
                  echo done; echo reason >&2";

    let output = run_script(script, folder.path(), PATIENT, &CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(output.stdout, b"done\n");
    assert_eq!(output.stderr, "reason");
    std::fs::write(folder.path().join("go"), "").unwrap();
    let survived = wait_for_file(folder.path(), "survived");
    let survived = tokio::time::timeout(PATIENT, survived).await;
    assert!(survived.is_ok(), "the program was closed together with git");
}

#[tokio::test]
async fn interruption_and_time_limit_stop_the_whole_process_tree() {
    for is_interrupted in [true, false] {
        let folder = tempfile::tempdir().unwrap();
        let interruption = CancellationToken::new();
        let interrupt = async {
            if is_interrupted {
                wait_for_file(folder.path(), "log").await;
                interruption.cancel();
            }
        };
        let limit = if is_interrupted {
            PATIENT
        } else {
            Duration::from_secs(2)
        };

        let script = run_script(ENDLESS, folder.path(), limit, &interruption);
        let (stopped, ()) = tokio::join!(script, interrupt);

        if is_interrupted {
            assert!(matches!(stopped, Err(ProcessError::Interrupted)));
        } else {
            assert!(matches!(stopped, Err(ProcessError::TimedOut(_))));
        }
        let written = || std::fs::metadata(folder.path().join("log")).map_or(0, |log| log.len());
        let before = written();
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(written(), before, "a child process went on");
    }
}

#[tokio::test]
async fn end_of_a_long_output_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let script = "head -c 300000 /dev/zero | tr '\\0' 'x' >&2; echo reason >&2; exit 3";

    let output = run_script(script, folder.path(), PATIENT, &CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(output.status.code(), Some(3));
    assert!(output.stderr.ends_with("xxreason"));
    assert_eq!(output.stderr.len() as u64, USUAL_OUTPUT_BYTES - 1);
}
