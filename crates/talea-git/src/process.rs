//! Avvio di un processo con limiti di tempo e di output.
//!
//! Se il chiamante abbandona l'attesa, il processo e i suoi figli vengono chiusi.

use std::borrow::Cow;
use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::ChildStdin;

/// Quanto basta per un messaggio di errore; il resto viene letto e scartato.
const STDERR_LIMIT_BYTES: u64 = 64 * 1024;
const READ_BUFFER_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ProcessLimits {
    pub(crate) time: Duration,
    pub(crate) stdout_bytes: u64,
}

/// Console del processo su Windows. Gli altri sistemi non ne hanno bisogno.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Console {
    /// Invisibile, e condivisa con i programmi che il processo avvia a sua volta.
    Hidden,
    /// Nessuna: ogni avvio dura circa 35 ms in meno. Un programma avviato dal processo aprirebbe
    /// però una finestra propria, quindi vale solo per chi non ne avvia.
    Absent,
}

#[derive(Debug)]
pub(crate) struct ProcessRequest<'a> {
    pub(crate) program: &'a Path,
    pub(crate) arguments: Vec<OsString>,
    pub(crate) directory: Option<&'a Path>,
    pub(crate) set_variables: Vec<(Cow<'static, str>, OsString)>,
    pub(crate) removed_variables: &'static [&'static str],
    pub(crate) limits: ProcessLimits,
    pub(crate) console: Console,
    /// Testo da consegnare al processo. Se è vuoto il processo non riceve nulla.
    pub(crate) input: Vec<u8>,
}

#[derive(Debug)]
pub(crate) struct FinishedProcess {
    pub(crate) status: ExitStatus,
    pub(crate) stderr: String,
}

#[derive(Debug)]
pub(crate) struct ProcessOutput {
    pub(crate) status: ExitStatus,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: String,
}

#[derive(Debug)]
pub(crate) enum ProcessError {
    Start(io::Error),
    Communication(io::Error),
    TimedOut(Duration),
    OutputTooLarge(u64),
}

pub(crate) async fn run(request: ProcessRequest<'_>) -> Result<ProcessOutput, ProcessError> {
    let mut stdout = Vec::new();
    let finished = run_streaming(request, |part| stdout.extend_from_slice(part)).await?;
    Ok(ProcessOutput {
        status: finished.status,
        stdout,
        stderr: finished.stderr,
    })
}

/// Come [`run`], ma consegna l'output a pezzi mentre arriva.
pub(crate) async fn run_streaming(
    request: ProcessRequest<'_>,
    receive: impl FnMut(&[u8]),
) -> Result<FinishedProcess, ProcessError> {
    let time_limit = request.limits.time;
    tokio::time::timeout(time_limit, run_to_completion(request, receive))
        .await
        .unwrap_or(Err(ProcessError::TimedOut(time_limit)))
}

async fn run_to_completion(
    request: ProcessRequest<'_>,
    receive: impl FnMut(&[u8]),
) -> Result<FinishedProcess, ProcessError> {
    let mut process = RunningProcess::start(&request).map_err(ProcessError::Start)?;
    let stdin = process.child.stdin().take();
    let (stdout, stderr) = process.take_output().map_err(ProcessError::Communication)?;
    // Tutto procede insieme: se una lettura si fermasse, il processo resterebbe bloccato appena
    // riempito il buffer.
    let (stderr, (), ()) = tokio::try_join!(
        read_beginning(stderr),
        deliver(stdout, request.limits.stdout_bytes, receive),
        write_input(stdin, &request.input),
    )?;
    let status = process.wait().await.map_err(ProcessError::Communication)?;
    Ok(FinishedProcess { status, stderr })
}

/// Processo in corso: se viene abbandonato prima della fine, chiude tutto il suo albero.
struct RunningProcess {
    child: Box<dyn ChildWrapper>,
    finished: bool,
}

impl RunningProcess {
    fn start(request: &ProcessRequest<'_>) -> io::Result<Self> {
        let mut command = CommandWrap::with_new(request.program, |command| {
            command.args(&request.arguments);
            if let Some(directory) = request.directory {
                command.current_dir(directory);
            }
            for name in request.removed_variables {
                command.env_remove(name);
            }
            for (name, value) in &request.set_variables {
                command.env(name.as_ref(), value);
            }
            let stdin = if request.input.is_empty() {
                Stdio::null()
            } else {
                Stdio::piped()
            };
            command
                .stdin(stdin)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
        });
        command.wrap(KillOnDrop);
        prepare_for_platform(&mut command, request.console);
        Ok(Self {
            child: command.spawn()?,
            finished: false,
        })
    }

    fn take_output(
        &mut self,
    ) -> io::Result<(tokio::process::ChildStdout, tokio::process::ChildStderr)> {
        let missing = || io::Error::other("process output is not available");
        let stdout = self.child.stdout().take().ok_or_else(missing)?;
        let stderr = self.child.stderr().take().ok_or_else(missing)?;
        Ok((stdout, stderr))
    }

    /// Attende solo il processo principale: aspettare tutto l'albero bloccherebbe Talea su un
    /// eventuale servizio che git lascia attivo in background.
    async fn wait(&mut self) -> io::Result<ExitStatus> {
        let status = self.child.inner_mut().wait().await?;
        self.finished = true;
        Ok(status)
    }
}

impl Drop for RunningProcess {
    fn drop(&mut self) {
        if !self.finished
            && let Err(error) = self.child.start_kill()
        {
            tracing::warn!(%error, "could not stop an abandoned process");
        }
    }
}

/// Tiene insieme il processo e i suoi figli, per poterli chiudere tutti, e su Windows evita che
/// un'app grafica mostri una console a ogni comando.
#[cfg(windows)]
fn prepare_for_platform(command: &mut CommandWrap, console: Console) {
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let flags = match console {
        Console::Hidden => CREATE_NO_WINDOW,
        Console::Absent => DETACHED_PROCESS,
    };
    command.wrap(process_wrap::tokio::CreationFlags(flags));
    command.wrap(process_wrap::tokio::JobObject);
}

#[cfg(unix)]
fn prepare_for_platform(command: &mut CommandWrap, _: Console) {
    command.wrap(process_wrap::tokio::ProcessGroup::leader());
}

/// Consegna l'output pezzo per pezzo, finché resta nel limite.
async fn deliver(
    mut stdout: impl AsyncRead + Unpin,
    limit_bytes: u64,
    mut receive: impl FnMut(&[u8]),
) -> Result<(), ProcessError> {
    let mut buffer = vec![0; READ_BUFFER_BYTES];
    let mut remaining = limit_bytes;
    loop {
        let read = stdout
            .read(&mut buffer)
            .await
            .map_err(ProcessError::Communication)?;
        if read == 0 {
            return Ok(());
        }
        remaining = u64::try_from(read)
            .ok()
            .and_then(|read| remaining.checked_sub(read))
            .ok_or(ProcessError::OutputTooLarge(limit_bytes))?;
        receive(&buffer[..read]);
    }
}

async fn write_input(stdin: Option<ChildStdin>, input: &[u8]) -> Result<(), ProcessError> {
    let Some(mut stdin) = stdin else {
        return Ok(());
    };
    match stdin.write_all(input).await {
        // Il processo ha già finito: il motivo sta nel suo codice di uscita e nei suoi messaggi.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        written => written.map_err(ProcessError::Communication),
    }
}

async fn read_beginning(mut reader: impl AsyncRead + Unpin) -> Result<String, ProcessError> {
    let mut content = Vec::new();
    (&mut reader)
        .take(STDERR_LIMIT_BYTES)
        .read_to_end(&mut content)
        .await
        .map_err(ProcessError::Communication)?;
    tokio::io::copy(&mut reader, &mut tokio::io::sink())
        .await
        .map_err(ProcessError::Communication)?;
    Ok(String::from_utf8_lossy(&content).trim_end().to_owned())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Console, ProcessError, ProcessLimits, ProcessRequest, run};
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
}
