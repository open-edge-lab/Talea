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

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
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
            let user = request.user.clone();
            let Some(place) = request.place() else {
                tracing::warn!(?request, "git asked for an account of an unusual place");
                return None;
            };
            match request.step {
                Step::Get => {
                    let account = desk.account(place, user, request.alone_at).await?;
                    describe(&account).into()
                }
                Step::Store => {
                    desk.accepted(&place, user.as_deref()).await;
                    Vec::new()
                }
                Step::Erase => {
                    desk.refused(&place, user.as_deref()).await;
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
    let arguments = env::args_os().skip(1);
    let arguments: Vec<_> = arguments
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let question = match read_call(&arguments, io::stdin().lock()) {
        Call::Question(question) => question,
        Call::Other => return None,
        Call::Ignored => return Some(ExitCode::SUCCESS),
        Call::Unreadable => return Some(ExitCode::FAILURE),
    };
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

/// Perché Talea è stata avviata, se intorno c'è un comando in rete.
#[derive(Debug, PartialEq, Eq)]
enum Call {
    Question(Question),
    /// Git chiede a un portachiavi qualcosa che questo non sa fare.
    Ignored,
    /// Una domanda che non si capisce: non deve sembrare un modo di aprire Talea.
    Unreadable,
    /// Le stesse variabili arrivano agli hook, che possono avviarla per altro.
    Other,
}

fn read_call(arguments: &[String], input: impl BufRead) -> Call {
    match arguments {
        [name, server @ .., step] if name == Assistant::FOR_GIT => {
            let alone_at = match server {
                [] => Some(None),
                [number] => number.parse().ok().map(Some),
                _ => None,
            };
            let (Some(alone_at), Some(step)) = (alone_at, Step::named(step)) else {
                return Call::Ignored;
            };
            let request = KeychainRequest::read(step, alone_at, input).map(Question::Git);
            request.map_or(Call::Unreadable, Call::Question)
        }
        [text] if !is_command(text) => Call::Question(Question::Ssh(text.clone())),
        _ => Call::Other,
    }
}

/// I comandi di Talea sono una parola sola, tutta minuscola, e le opzioni cominciano con un trattino.
fn is_command(text: &str) -> bool {
    text.starts_with('-') || text.bytes().all(|byte| byte.is_ascii_lowercase())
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
