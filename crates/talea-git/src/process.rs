//! Avvio di un processo con limiti di tempo e di output.

mod change;
mod input;
mod starting;

use std::borrow::Cow;
use std::ffi::OsString;
use std::fmt::Debug;
use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
use tokio::io::{AsyncRead, AsyncReadExt};

pub(crate) use self::change::{USUAL_OUTPUT_BYTES, run_change};
use self::input::write_input;
pub(crate) use self::input::{Gate, MORE_THAN_A_PIPE};
pub use self::starting::stop_starting_programs;
use crate::text::without_passwords;

/// Quanto basta per un messaggio di errore; il resto viene letto e scartato.
const STDERR_LIMIT_BYTES: u64 = 64 * 1024;
const READ_BUFFER_BYTES: usize = 64 * 1024;

/// Tempo concesso a un comando che di solito risponde subito. Durante le prove il PC può essere molto più occupato: con
/// un altro programma che prende tutto il processore, `git --exec-path` ci ha messo quaranta secondi.
pub(crate) const TIME_TO_ANSWER: Duration =
    Duration::from_secs(if cfg!(feature = "faults") { 180 } else { 30 });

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

/// Quanto un processo dipende da chi lo ha avviato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bond {
    /// Se nessuno lo aspetta più si chiude, con tutto ciò che ha avviato: vale per le letture.
    Tied,
    /// Va fino in fondo anche se Talea si chiude, e può lasciare accesi altri programmi: vale per le
    /// modifiche, da cui parte per esempio `gpg-agent`.
    Loose,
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
    pub(crate) bond: Bond,
    /// Testo da consegnare al processo. Se è vuoto il processo non riceve nulla.
    pub(crate) input: Vec<u8>,
    /// Se c'è, vale al posto di `input`.
    pub(crate) gate: Option<Gate>,
    pub(crate) companion: Option<&'a dyn Companion>,
}

/// Programma avviato dal processo, che deve aver finito anche lui prima di guardare com'è andata.
pub(crate) trait Companion: Debug + Sync {
    /// Vero se ha finito, o se non è mai partito.
    fn is_over(&self) -> bool;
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
    /// Fermato dall'utente.
    Interrupted,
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
    mut request: ProcessRequest<'_>,
    receive: impl FnMut(&[u8]),
) -> Result<FinishedProcess, ProcessError> {
    let mut process = RunningProcess::start(&request).map_err(ProcessError::Start)?;
    let gate = request.gate.take();
    let stdin = process.child.stdin().take();
    let (stdout, stderr) = process.take_output().map_err(ProcessError::Communication)?;
    // Tutto procede insieme: se una lettura si fermasse, il processo resterebbe bloccato appena
    // riempito il buffer.
    let (stderr, (), ()) = tokio::try_join!(
        read_beginning(stderr),
        deliver(stdout, request.limits.stdout_bytes, receive),
        write_input(stdin, &request.input, gate),
    )?;
    let status = process.wait().await.map_err(ProcessError::Communication)?;
    Ok(FinishedProcess { status, stderr })
}

/// Processo in corso. Se viene abbandonato prima della fine, segue il proprio [`Bond`].
struct RunningProcess {
    child: Box<dyn ChildWrapper>,
    bond: Bond,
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
            let stdin = if request.input.is_empty() && request.gate.is_none() {
                Stdio::null()
            } else {
                Stdio::piped()
            };
            command
                .stdin(stdin)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
        });
        if request.bond == Bond::Tied {
            command.wrap(KillOnDrop);
        }
        prepare_for_platform(&mut command, request.console);
        Ok(Self {
            child: starting::start(|| command.spawn())?,
            bond: request.bond,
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
        if self.bond == Bond::Tied
            && !self.finished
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
    Ok(errors_in(&content))
}

/// Ciò che ha scritto un programma fra gli errori. Può nominare l'indirizzo di un remoto: la password non va oltre.
fn errors_in(content: &[u8]) -> String {
    without_passwords(String::from_utf8_lossy(content).trim_end())
}

#[cfg(test)]
mod tests;
