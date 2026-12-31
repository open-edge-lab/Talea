//! Prove su processi veri.

use std::time::Duration;

use tokio::sync::oneshot;

use super::{
    Bond, Console, Gate, MORE_THAN_A_PIPE, ProcessError, ProcessLimits, ProcessRequest, run,
};
use crate::locate::{GitInstallation, SearchEnvironment};

/// Esegue uno script con la shell di git, in una cartella temporanea.
async fn run_script(
    script: &str,
    directory: &std::path::Path,
    limits: ProcessLimits,
) -> Result<super::ProcessOutput, ProcessError> {
    run_deciding(script, directory, limits, None).await
}

async fn run_deciding(
    script: &str,
    directory: &std::path::Path,
    limits: ProcessLimits,
    gate: Option<Gate>,
) -> Result<super::ProcessOutput, ProcessError> {
    let git = GitInstallation::find(&SearchEnvironment::from_process())
        .await
        .unwrap();
    run(ProcessRequest {
        program: git.executable(),
        arguments: vec![
            "-c".into(),
            format!("alias.script=!{script}").into(),
            "script".into(),
        ],
        directory: Some(directory),
        set_variables: vec![("PATH".into(), git.path().to_owned())],
        removed_variables: &[],
        limits,
        console: Console::Hidden,
        bond: Bond::Tied,
        input: Vec::new(),
        gate,
        companion: None,
    })
    .await
}

#[tokio::test]
async fn time_limit_stops_the_whole_process_tree() {
    let folder = tempfile::tempdir().unwrap();
    let limits = ProcessLimits {
        time: Duration::from_secs(2),
        stdout_bytes: 1024,
    };
    // Continua a scrivere finché qualcuno non lo ferma.
    let endless = "while true; do echo alive >> log; sleep 0.1; done";

    let result = run_script(endless, folder.path(), limits).await;

    assert!(
        matches!(result, Err(ProcessError::TimedOut(_))),
        "{result:?}"
    );
    let written = || std::fs::metadata(folder.path().join("log")).map_or(0, |log| log.len());
    let before = written();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(written(), before, "a child process outlived the limit");
}

#[tokio::test]
async fn output_beyond_the_limit_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let limits = ProcessLimits {
        time: Duration::from_secs(20),
        stdout_bytes: 10,
    };

    let result = run_script("echo 0123456789", folder.path(), limits).await;
    assert!(
        matches!(result, Err(ProcessError::OutputTooLarge(10))),
        "{result:?}"
    );

    let result = run_script("printf 0123456789", folder.path(), limits).await;
    assert_eq!(result.unwrap().stdout, b"0123456789");
}

#[tokio::test]
async fn long_error_output_does_not_block_the_process() {
    let folder = tempfile::tempdir().unwrap();
    let limits = ProcessLimits {
        time: Duration::from_secs(20),
        stdout_bytes: 1024,
    };
    let script = "head -c 300000 /dev/zero | tr '\\0' 'x' >&2; echo done";

    let output = run_script(script, folder.path(), limits).await.unwrap();

    assert_eq!(output.stdout, b"done\n");
    assert_eq!(output.stderr.len(), 64 * 1024);
}

/// Il resto del testo si decide quando il processo sta già leggendo, non appena è partito. Se non arriva, il testo
/// finisce lì.
#[tokio::test]
async fn a_text_is_decided_while_the_process_reads() {
    let limits = ProcessLimits {
        time: Duration::from_secs(60),
        stdout_bytes: 1024,
    };
    for rest in [Some("the end"), None] {
        let folder = tempfile::tempdir().unwrap();
        let (received, is_received) = oneshot::channel();
        let (answer, decided) = oneshot::channel();
        let gate = Gate {
            preamble: vec![b'-'; MORE_THAN_A_PIPE],
            received,
            rest: decided,
        };
        let script = "sleep 1; touch reading; wc -c";
        let running = run_deciding(script, folder.path(), limits, Some(gate));
        let deciding = async {
            is_received.await.unwrap();
            assert!(folder.path().join("reading").exists(), "too early");
            match rest {
                Some(rest) => answer.send(rest.into()).unwrap(),
                None => drop(answer),
            }
        };
        let (output, ()) = tokio::join!(running, deciding);
        let received = String::from_utf8(output.unwrap().stdout).unwrap();
        let expected = MORE_THAN_A_PIPE + rest.map_or(0, str::len);
        assert_eq!(received.trim(), expected.to_string());
    }
}
