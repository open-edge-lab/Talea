//! Prove su processi veri.

use std::path::Path;
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

use super::{LARGEST_OUTPUT_BYTES, run_change};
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
    };
    run_change(request, interruption).await
}

const PATIENT: Duration = Duration::from_secs(30);

/// Un hook può lasciare acceso un programma, che eredita l'output e non lo chiude mai.
#[tokio::test]
async fn programs_left_running_are_neither_awaited_nor_closed() {
    let folder = tempfile::tempdir().unwrap();
    let started = Instant::now();
    let script = "(sleep 2 && touch survived) & echo done; echo reason >&2";

    let output = run_script(script, folder.path(), PATIENT, &CancellationToken::new())
        .await
        .unwrap();

    assert!(started.elapsed() < Duration::from_millis(1900), "awaited");
    assert_eq!(output.stdout, b"done\n");
    assert_eq!(output.stderr, "reason");
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert!(
        folder.path().join("survived").exists(),
        "the program was closed together with git"
    );
}

#[tokio::test]
async fn interruption_and_time_limit_stop_the_whole_process_tree() {
    let interruption = CancellationToken::new();
    let interrupt = async {
        tokio::time::sleep(Duration::from_millis(700)).await;
        interruption.cancel();
    };
    let folder = tempfile::tempdir().unwrap();
    let script = "sleep 2 && touch survived";
    let started = Instant::now();

    let uninterrupted = CancellationToken::new();
    let (interrupted, limited, ()) = tokio::join!(
        run_script(script, folder.path(), PATIENT, &interruption),
        run_script(
            script,
            folder.path(),
            Duration::from_millis(700),
            &uninterrupted
        ),
        interrupt
    );

    assert!(matches!(interrupted, Err(ProcessError::Interrupted)));
    assert!(matches!(limited, Err(ProcessError::TimedOut(_))));
    assert!(started.elapsed() < Duration::from_secs(2));
    tokio::time::sleep(Duration::from_millis(1800)).await;
    assert!(
        !folder.path().join("survived").exists(),
        "a child process went on"
    );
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
    assert_eq!(output.stderr.len(), LARGEST_OUTPUT_BYTES - 1);
}
