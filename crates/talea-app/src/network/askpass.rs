//! Canale privato con cui git e ssh chiedono a Talea un nome, una password o una conferma.
//!
//! Loro sanno solo avviare un programma e leggere ciò che scrive. Quel programma è Talea stessa: trova il canale nelle
//! variabili, consegna la domanda a chi l'ha avviato e ne riporta la risposta. Così una password non passa mai da
//! argomenti, indirizzi, file o log.

mod channel;

use std::env;
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Write};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use data_encoding::HEXLOWER;
use serde::{Deserialize, Serialize};
use talea_core::SecretText;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio_util::task::AbortOnDropHandle;

use self::channel::{Address, Listener};
use super::desk::QuestionDesk;

const CHANNEL: &str = "TALEA_ASKPASS_CHANNEL";
const SECRET: &str = "TALEA_ASKPASS_SECRET";

/// Una domanda è lunga poche righe.
const LONGEST_QUESTION: u64 = 64 * 1024;
/// Chi apre il canale la domanda ce l'ha già.
const PATIENCE: Duration = Duration::from_secs(10);

#[derive(Debug, Serialize, Deserialize)]
struct Asked {
    /// Dimostra che chi chiede è stato avviato dal comando in corso.
    secret: String,
    text: String,
}

/// Aperto finché dura un comando.
#[derive(Debug)]
pub struct QuestionChannel {
    address: Address,
    secret: String,
    _listening: AbortOnDropHandle<()>,
}

impl QuestionChannel {
    pub fn open(desk: Arc<QuestionDesk>) -> io::Result<Self> {
        let secret = random_name()?;
        let (address, mut listener) = Listener::open(&random_name()?)?;
        let expected = secret.clone();
        let listening = tokio::spawn(async move {
            loop {
                match listener.next().await {
                    Ok(stream) => {
                        let (desk, expected) = (Arc::clone(&desk), expected.clone());
                        // Finisce da sé: chi chiede se ne va, o il comando finisce e il banco si chiude.
                        tokio::spawn(async move { serve(stream, &desk, &expected).await });
                    }
                    Err(error) => {
                        tracing::warn!(%error, "git can no longer ask questions");
                        break;
                    }
                }
            }
        });
        Ok(Self {
            address,
            secret,
            _listening: AbortOnDropHandle::new(listening),
        })
    }

    pub fn variables(&self) -> Vec<(&'static str, OsString)> {
        vec![
            (CHANNEL, self.address.as_os_str().to_owned()),
            (SECRET, self.secret.clone().into()),
        ]
    }
}

fn random_name() -> io::Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    Ok(HEXLOWER.encode(&bytes))
}

async fn serve(stream: impl AsyncRead + AsyncWrite, desk: &QuestionDesk, secret: &str) {
    let (reader, mut writer) = tokio::io::split(stream);
    let mut reader = tokio::io::BufReader::new(reader);
    let mut line = String::new();
    let mut beginning = (&mut reader).take(LONGEST_QUESTION);
    let read = tokio::time::timeout(PATIENCE, beginning.read_line(&mut line)).await;
    let asked = match read {
        Ok(Ok(_)) => serde_json::from_str::<Asked>(&line).ok(),
        _ => None,
    };
    let Some(asked) = asked.filter(|asked| asked.secret == secret) else {
        tracing::warn!("a question from a stranger was ignored");
        return;
    };
    let mut nothing = [0];
    let answer = tokio::select! {
        answer = desk.ask(&asked.text) => answer,
        // Chi l'ha fatta è stato chiuso, per esempio perché l'utente ha toccato la chiave di sicurezza.
        _ = reader.read(&mut nothing) => return,
    };
    let answer = answer.as_ref().map(SecretText::reveal);
    let delivered = match serde_json::to_vec(&answer) {
        Ok(mut answer) => {
            answer.push(b'\n');
            writer.write_all(&answer).await
        }
        Err(error) => Err(error.into()),
    };
    if let Err(error) = delivered {
        tracing::debug!(%error, "nobody was waiting for the answer any more");
    }
    // Su Windows ciò che non è stato letto andrebbe perso chiudendo il canale.
    let _ = tokio::time::timeout(PATIENCE, reader.read(&mut nothing)).await;
}

/// Se è stato git, o ssh, ad avviare Talea per fare una domanda, la fa e restituisce il codice con cui uscire. Da
/// chiamare prima di ogni altra cosa.
pub fn ask_for_git() -> Option<ExitCode> {
    let channel = env::var_os(CHANNEL)?;
    let secret = env::var(SECRET).ok()?;
    let mut arguments = env::args_os().skip(1);
    let (Some(text), None) = (arguments.next(), arguments.next()) else {
        return None;
    };
    let text = text.to_string_lossy().into_owned();
    // Le stesse variabili arrivano agli hook, che possono avviare Talea per altro: ma i suoi comandi sono una parola.
    if !text.trim().contains(' ') {
        return None;
    }
    let answer = ask(&Address::from(channel), &Asked { secret, text });
    Some(match answer {
        Ok(Some(answer)) if writeln!(io::stdout(), "{answer}").is_ok() => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    })
}

fn ask(address: &Address, asked: &Asked) -> io::Result<Option<String>> {
    let mut stream = address.connect()?;
    let mut question = serde_json::to_vec(asked)?;
    question.push(b'\n');
    stream.write_all(&question)?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer)?;
    Ok(serde_json::from_str(&answer)?)
}

#[cfg(test)]
mod tests;
