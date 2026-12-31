//! Processo che modifica qualcosa: va fino in fondo, a meno che qualcuno chieda di fermarlo.

use std::io;
use std::pin::pin;
use std::time::Duration;

use talea_core::Transfer;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::watch;
use tokio::time::{sleep, timeout};
use tokio_util::sync::CancellationToken;

use super::{
    Companion, ProcessError, ProcessOutput, ProcessRequest, READ_BUFFER_BYTES, RunningProcess,
    errors_in, write_input,
};
use crate::progress::ProgressSieve;

/// Attesa dell'output dopo la fine del processo. Un programma lasciato acceso da un hook può tenerlo
/// aperto per sempre.
const LAST_OUTPUT: Duration = Duration::from_millis(250);

/// Attesa di un programma rimasto solo, perché qualcuno ha fermato il processo che lo aveva avviato.
const TIME_ALONE: Duration = Duration::from_secs(10);
const NEXT_LOOK: Duration = Duration::from_millis(50);

/// Tempo perché il sistema liberi i file di un programma appena chiuso.
const LAST_MOMENTS: Duration = Duration::from_millis(200);

/// Tempo per chiudersi in ordine, togliendo i propri file temporanei.
#[cfg(unix)]
const ORDERLY_STOP: Duration = Duration::from_secs(2);

/// Quanto si conserva di ciò che scrive, se non serve altro: conta la fine, dove di solito c'è il motivo di un rifiuto.
pub(crate) const USUAL_OUTPUT_BYTES: u64 = 64 * 1024;

/// Come [`super::run`], per un processo che può avviarne altri destinati a sopravvivergli. Con `progress`,
/// l'avanzamento che scrive fra gli errori finisce lì.
pub(crate) async fn run_change(
    mut request: ProcessRequest<'_>,
    interruption: &CancellationToken,
    progress: Option<&watch::Sender<Option<Transfer>>>,
) -> Result<ProcessOutput, ProcessError> {
    let mut process = RunningProcess::start(&request).map_err(ProcessError::Start)?;
    let gate = request.gate.take();
    let stdin = process.child.stdin().take();
    let (stdout, stderr) = process.take_output().map_err(ProcessError::Communication)?;
    let mut output = Tail::of(request.limits.stdout_bytes);
    let mut errors = Tail::of(USUAL_OUTPUT_BYTES);
    let ended = {
        let mut exchange = pin!(async {
            tokio::try_join!(
                output.read(stdout),
                errors.read_apart_from(progress, stderr),
                write_input(stdin, &request.input, gate)
            )
        });
        let mut limit = pin!(sleep(request.limits.time));
        let mut is_exchanging = true;
        let ended = loop {
            tokio::select! {
                exchanged = &mut exchange, if is_exchanging => {
                    is_exchanging = false;
                    if let Err(error) = exchanged {
                        // Com'è andata lo dice comunque il codice di uscita.
                        tracing::debug!(?error, "the output of a change was interrupted");
                    }
                }
                status = process.wait() => break status.map_err(ProcessError::Communication),
                () = interruption.cancelled() => break Err(ProcessError::Interrupted),
                () = &mut limit => break Err(ProcessError::TimedOut(request.limits.time)),
            }
        };
        if ended.is_ok() && is_exchanging {
            // Alla scadenza si usa ciò che è arrivato: chi tiene aperto l'output non è più git.
            let _is_complete = timeout(LAST_OUTPUT, &mut exchange).await.is_ok();
        }
        ended
    };
    match ended {
        Ok(status) => {
            if let Some(companion) = request.companion {
                process.see_off(companion).await;
            }
            Ok(ProcessOutput {
                status,
                stdout: output.into_bytes(),
                stderr: errors.into_text(),
            })
        }
        Err(error) => {
            if let Err(error) = process.stop().await {
                tracing::warn!(%error, "could not stop a change");
            }
            Err(error)
        }
    }
}

/// Fine di un testo, di cui l'inizio si può perdere.
#[derive(Debug)]
struct Tail {
    content: Vec<u8>,
    largest_bytes: usize,
}

impl Tail {
    fn of(largest_bytes: u64) -> Self {
        Self {
            content: Vec::new(),
            largest_bytes: usize::try_from(largest_bytes).unwrap_or(usize::MAX),
        }
    }

    async fn read(&mut self, reader: impl AsyncRead + Unpin) -> Result<(), ProcessError> {
        for_each_part(reader, |part| self.push(part)).await
    }

    async fn read_apart_from(
        &mut self,
        progress: Option<&watch::Sender<Option<Transfer>>>,
        reader: impl AsyncRead + Unpin,
    ) -> Result<(), ProcessError> {
        let Some(progress) = progress else {
            return self.read(reader).await;
        };
        let mut sieve = ProgressSieve::default();
        let sifting = for_each_part(reader, |part| {
            if let Some(transfer) = sieve.sift(part, |line| self.push(line)) {
                progress.send_replace(Some(transfer));
            }
        });
        let outcome = sifting.await;
        self.push(&sieve.rest());
        outcome
    }

    fn push(&mut self, part: &[u8]) {
        self.content.extend_from_slice(part);
        // Non a ogni byte: ogni volta si sposta tutto il resto, e l'altro computer può scriverne quanti ne vuole.
        if self.content.len() / 2 > self.largest_bytes {
            self.shorten();
        }
    }

    fn shorten(&mut self) {
        let excess = self.content.len().saturating_sub(self.largest_bytes);
        self.content.drain(..excess);
    }

    fn into_bytes(mut self) -> Vec<u8> {
        self.shorten();
        self.content
    }

    fn into_text(self) -> String {
        errors_in(&self.into_bytes())
    }
}

async fn for_each_part(
    mut reader: impl AsyncRead + Unpin,
    mut receive: impl FnMut(&[u8]),
) -> Result<(), ProcessError> {
    let mut buffer = vec![0; READ_BUFFER_BYTES];
    loop {
        let read = reader.read(&mut buffer).await;
        match read.map_err(ProcessError::Communication)? {
            0 => return Ok(()),
            read => receive(&buffer[..read]),
        }
    }
}

impl RunningProcess {
    /// Aspetta un programma avviato dal processo, che è finito. Di solito ha finito prima lui: altrimenti qualcuno ha
    /// fermato uno dei due, e se l'altro non finisce si chiude.
    async fn see_off(&mut self, companion: &dyn Companion) {
        let ended = async {
            while !companion.is_over() {
                sleep(NEXT_LOOK).await;
            }
        };
        if timeout(TIME_ALONE, ended).await.is_ok() {
            return;
        }
        if let Err(error) = self.child.start_kill() {
            // Di solito perché non c'è già più nessuno.
            tracing::debug!(%error, "nothing left to stop");
        }
        sleep(LAST_MOMENTS).await;
    }

    /// Chiude il processo e tutto ciò che ha avviato, e aspetta che abbia lasciato i suoi file.
    #[cfg(windows)]
    async fn stop(&mut self) -> io::Result<()> {
        self.child.start_kill()?;
        self.wait().await.map(drop)
    }

    /// Prima lo chiede con garbo: così git toglie i file con cui aveva prenotato una scrittura.
    #[cfg(unix)]
    async fn stop(&mut self) -> io::Result<()> {
        const TERMINATE: i32 = 15;
        self.child.signal(TERMINATE)?;
        if let Ok(ended) = timeout(ORDERLY_STOP, self.wait()).await {
            return ended.map(drop);
        }
        self.child.start_kill()?;
        self.wait().await.map(drop)
    }
}

#[cfg(test)]
mod tests;
