//! Prove su processi veri.

use std::time::{Duration, Instant};

use super::{Bond, Console, ProcessError, ProcessLimits, ProcessRequest, run};
use crate::locate::{GitInstallation, SearchEnvironment};

/// Esegue uno script con la shell di git, in una cartella temporanea.
async fn run_script(
    script: &str,
    directory: &std::path::Path,
    limits: ProcessLimits,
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
    })
    .await
}

#[tokio::test]
async fn time_limit_stops_the_whole_process_tree() {
    let folder = tempfile::tempdir().unwrap();
    let limits = ProcessLimits {
        time: Duration::from_millis(1500),
        stdout_bytes: 1024,
    };
    let started = Instant::now();

    let result = run_script("sleep 3 && touch survived", folder.path(), limits).await;

    assert!(
        matches!(result, Err(ProcessError::TimedOut(_))),
        "{result:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(3));
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert!(
        !folder.path().join("survived").exists(),
        "a child process outlived the limit"
    );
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
