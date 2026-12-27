//! Canale privato con cui git e ssh chiedono a Talea un nome, una password o una conferma.
//!
//! Loro sanno solo avviare un programma e leggere ciò che scrive. Quel programma è Talea stessa: trova il canale nelle
//! variabili, consegna la domanda a chi l'ha avviato e ne riporta la risposta. Così una password non passa mai da
//! argomenti, indirizzi, file o log.
//!
//! Git si rivolge a lei come a un portachiavi, ssh con una frase. Non vanno mai confusi: vedi [`super::keychain`].

mod channel;

use std::env;
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Write};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use data_encoding::HEXLOWER;
use serde::{Deserialize, Serialize};
use talea_git::Assistant;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio_util::task::AbortOnDropHandle;

use self::channel::{Address, Listener};
use super::desk::QuestionDesk;
use super::keychain::{KeychainRequest, Step, describe};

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
    question: Question,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Question {
    Git(KeychainRequest),
    Ssh(String),
}

/// Righe da scrivere a chi ha chiesto. Mancano se nessuno ha voluto rispondere.
type Reply = Option<Vec<String>>;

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
    let reply = tokio::select! {
        reply = reply_to(asked.question, desk) => reply,
        // Chi l'ha fatta è stato chiuso, per esempio perché l'utente ha toccato la chiave di sicurezza.
        _ = reader.read(&mut nothing) => return,
    };
    let delivered = match serde_json::to_vec(&reply) {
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

async fn reply_to(question: Question, desk: &QuestionDesk) -> Reply {
    let lines = match question {
        Question::Ssh(text) => vec![desk.text(&text).await?.reveal().to_owned()],
        Question::Git(request) => {
            let (step, user) = (request.step, request.user.clone());
            let Some(place) = request.place() else {
                tracing::warn!(?request, "git asked for an account of an unusual place");
                return None;
            };
            match step {
                Step::Get => describe(&desk.account(place, user).await?).into(),
                Step::Store => {
                    desk.accepted(&place, user.as_deref());
                    Vec::new()
                }
                Step::Erase => {
                    desk.refused(&place, user.as_deref());
                    Vec::new()
                }
            }
        }
    };
    // Chi riceve leggerebbe una riga in più.
    let is_one_line = |line: &String| !line.contains(['\n', '\r', '\0']);
    lines.iter().all(is_one_line).then_some(lines)
}

/// Se è stato git, o ssh, ad avviare Talea per fare una domanda, la fa e restituisce il codice con cui uscire. Da
/// chiamare prima di ogni altra cosa.
pub fn ask_for_git() -> Option<ExitCode> {
    let channel = env::var_os(CHANNEL)?;
    let secret = env::var(SECRET).ok()?;
    let question = question_in(env::args_os().skip(1))?;
    let reply = ask(&Address::from(channel), &Asked { secret, question });
    let written = match reply {
        Ok(Some(lines)) => lines
            .iter()
            .try_for_each(|line| writeln!(io::stdout(), "{line}")),
        Ok(None) => Err(io::Error::other("nobody answered")),
        Err(error) => Err(error),
    };
    Some(match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    })
}

/// Domanda contenuta negli argomenti. Le stesse variabili arrivano agli hook, che possono avviare Talea per altro: allora
/// non ce n'è nessuna.
fn question_in(arguments: impl Iterator<Item = OsString>) -> Option<Question> {
    let arguments: Vec<_> = arguments
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    match arguments.as_slice() {
        [name, step] if name == Assistant::FOR_GIT => {
            KeychainRequest::read(step, io::stdin().lock()).map(Question::Git)
        }
        // I comandi di Talea sono una parola sola.
        [text] if text.trim().contains(' ') => Some(Question::Ssh(text.clone())),
        _ => None,
    }
}

fn ask(address: &Address, asked: &Asked) -> io::Result<Reply> {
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
