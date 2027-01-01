//! Il testo che si consegna a un processo.

use std::io;

use tokio::io::AsyncWriteExt;
use tokio::process::ChildStdin;
use tokio::sync::oneshot;

use super::ProcessError;

/// Più di quanto tenga una pipe. Su Windows sono 64 KB, e lì git legge una lettera alla volta: con 256 ogni file messo in
/// stage aspettava venti millisecondi in più. Altrove leggere non costa nulla, e dove le pagine di memoria sono più
/// grandi una pipe arriva a 256.
pub(crate) const MORE_THAN_A_PIPE: usize = if cfg!(windows) { 96 } else { 256 } * 1024;

/// Un testo che si decide mentre il processo aspetta di riceverlo.
#[derive(Debug)]
pub(crate) struct Gate {
    /// Ciò che si consegna subito. Se è almeno [`MORE_THAN_A_PIPE`], finisce solo quando il processo sta leggendo.
    pub(crate) preamble: Vec<u8>,
    /// Dice che è arrivato.
    pub(crate) received: oneshot::Sender<()>,
    /// Il resto. Se non arriva, per il processo il testo finisce lì.
    pub(crate) rest: oneshot::Receiver<Vec<u8>>,
}

pub(super) async fn write_input(
    stdin: Option<ChildStdin>,
    input: &[u8],
    gate: Option<Gate>,
) -> Result<(), ProcessError> {
    let Some(mut stdin) = stdin else {
        return Ok(());
    };
    let written = match gate {
        Some(gate) => write_deciding(&mut stdin, gate).await,
        None => stdin.write_all(input).await,
    };
    match written {
        // Il processo ha già finito: il motivo sta nel suo codice di uscita e nei suoi messaggi.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        written => written.map_err(ProcessError::Communication),
    }
}

async fn write_deciding(stdin: &mut ChildStdin, gate: Gate) -> io::Result<()> {
    stdin.write_all(&gate.preamble).await?;
    // Su Windows si scrive da un altro thread: senza, si saprebbe solo che ha cominciato.
    stdin.flush().await?;
    // Se chi decide ha già rinunciato, non arriva nemmeno il resto.
    let _ = gate.received.send(());
    match gate.rest.await {
        Ok(rest) => stdin.write_all(&rest).await,
        Err(_) => Ok(()),
    }
}
