//! Un pull provato fino in fondo: che cosa c'era prima, che cosa c'è dopo, e che cosa manca.

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::process::Command;

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::chance::joined_by_hand;
use super::shapes::{APART, THEIR_WORD};
use crate::operations::tests::bench::Bench;
use crate::operations::tests::composed::compose;

/// Di chi è la versione che si tiene, quando non possono stare insieme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Author {
    Me,
    Colleague,
    /// Le righe di tutti e due, una parte dopo l'altra: come nell'editor. Se un file non si unisce, la mia.
    Both,
}

impl Author {
    /// Come si chiama per git la sua parte: riapplicando qualcosa sopra ai commit del collega, le due si scambiano.
    fn sides(self, paused: &Value) -> &'static [&'static str] {
        let is_mine_ours = paused["kind"] == "merge";
        match self {
            Self::Me if is_mine_ours => &["ours"],
            Self::Me => &["theirs"],
            Self::Colleague if is_mine_ours => &["theirs"],
            Self::Colleague => &["ours"],
            Self::Both if is_mine_ours => &["ours", "theirs"],
            Self::Both => &["theirs", "ours"],
        }
    }
}

/// In ogni file in conflitto tiene la versione della stessa persona, o di tutte e due.
pub async fn choose_everywhere(bench: &Bench, author: Author) -> Result<Value, ErrorCode> {
    let status = bench.status().await;
    let sides = author.sides(&status["paused"]);
    for file in status["conflicted"].as_array().unwrap() {
        let path = &file["path"];
        if author == Author::Both {
            let read = bench.try_call("conflict.read", json!({ "path": path }));
            let read = read.await?;
            // Lo dice anche l'editor, e chi ci ha scritto non ci salva sopra. Se Talea non lo dicesse, qui sparirebbe.
            let name = path.as_str().unwrap();
            if read["isWrittenByHand"] == true && joined_by_hand(bench, name).await? {
                continue;
            }
            if read["kind"] == "text" {
                let text = compose(&read, sides);
                let input = json!({ "path": path, "text": text, "version": read["version"] });
                bench.try_call("conflict.write", input).await?;
                continue;
            }
        }
        let input = json!({ "path": path, "side": sides[0] });
        bench.try_call("conflict.choose", input).await?;
    }
    Ok(Value::Null)
}

/// Parole che ho scritto io, ovunque si trovino in ciò che vede l'utente.
pub fn my_words<'a>(picture: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let words = picture.into_iter().flat_map(|line| {
        line.match_indices("MINE-").map(|(start, _)| {
            let word = line[start..].chars();
            word.take_while(|char| char.is_ascii_uppercase() || *char == '-')
                .collect()
        })
    });
    words.collect()
}

/// Quali di queste parole non si trovano più: né nella cartella, né in stage, né nell'ultimo commit, né in uno degli
/// stash, che Talea mostra.
pub fn missing_words(bench: &Bench, words: &BTreeSet<String>) -> Vec<String> {
    let picture = bench.picture();
    let mut missing = words - &my_words(picture.iter().map(String::as_str));
    let mut places = vec!["--cached".to_owned(), "HEAD".to_owned()];
    for number in 0..bench.stashes() {
        places.extend(["", "^2", "^3"].map(|parent| format!("stash@{{{number}}}{parent}")));
    }
    for place in places {
        if missing.is_empty() {
            break;
        }
        // Un nome che non esiste, come il terzo genitore di uno stash senza file nuovi, non contiene nulla.
        let output = Command::new("git")
            .args(["grep", "-h", "--text", "-e", "MINE-", &place])
            .current_dir(bench.test.work_tree())
            .envs(bench.test.variables())
            .output()
            .unwrap();
        missing = &missing - &my_words(String::from_utf8_lossy(&output.stdout).lines());
    }
    missing.into_iter().collect()
}

/// Vero se fra le mie modifiche ce n'è una che toglie il lavoro del collega.
pub fn takes_away_theirs(bench: &Bench) -> bool {
    takes_away(bench, THEIR_WORD)
}

/// Vero se fra le mie modifiche ce n'è una che toglie delle righe con questa parola. In un file a cui ho cambiato nome
/// le righe si spostano: ne spariscono tante quante ne compaiono.
fn takes_away(bench: &Bench, word: &str) -> bool {
    [&["diff", "HEAD"][..], &["diff", "--cached", "HEAD"]]
        .iter()
        .any(|arguments| {
            let options = ["--no-renames", "--text"];
            let difference = bench.test.git(&[arguments, &options[..]].concat());
            let count = |sign| {
                let lines = difference.lines();
                let known = lines.filter(|it| it.starts_with(sign) && it.contains(word));
                known.count()
            };
            count('-') > count('+')
        })
}

/// Con `TELL=1` racconta come si è arrivati fin lì.
pub fn tell(bench: &Bench, moment: &str, answer: &impl Debug) {
    if std::env::var_os("TELL").is_none() {
        return;
    }
    println!("TELL {moment}: {answer:?}");
    for arguments in [
        &["status", "--porcelain"][..],
        &["stash", "list"],
        &["log", "--oneline"],
    ] {
        println!("TELL   {arguments:?}: {:?}", bench.test.git(arguments));
    }
    for line in bench.picture().split_off(2) {
        println!("TELL   {}", line.chars().take(400).collect::<String>());
    }
}

/// Il repository in un certo momento, con ciò che l'utente vede di ogni file.
#[derive(PartialEq, Eq)]
struct Known {
    picture: Vec<String>,
    /// File che git deve ignorare, e stato che mostra il terminale.
    flags: String,
    status: String,
}

impl Known {
    fn of(bench: &Bench) -> Self {
        let flags = bench.test.git(&["ls-files", "-v"]);
        let flags = flags.lines().filter(|line| !line.starts_with('H'));
        Self {
            picture: bench.picture(),
            flags: flags.collect::<Vec<_>>().join(", "),
            status: bench.test.git(&["status", "--porcelain"]),
        }
    }

    fn lines(&self) -> impl Iterator<Item = &str> {
        self.picture.iter().flat_map(|part| part.lines())
    }

    /// Ciò che c'è qui e non nell'altro.
    fn without(&self, other: &Self) -> Vec<String> {
        let known: BTreeSet<_> = other.lines().collect();
        let lines = self.lines().filter(|line| !known.contains(line));
        lines.map(|line| line.chars().take(160).collect()).collect()
    }
}

/// Un pull da portare in fondo, o da abbandonare, tenendo conto di ciò che non va.
pub struct Trial {
    bench: Bench,
    before: Known,
    words: BTreeSet<String>,
    /// Come si riceve.
    pull: (&'static str, Value),
    /// Vero se dove le due parti non si scontrano devono restare tutte e due, qualunque versione si scelga.
    joins_by_line: bool,
    pub problems: Vec<String>,
}

impl Trial {
    pub fn new(bench: Bench, pull: (&'static str, Value), joins_by_line: bool) -> Self {
        let before = Known::of(&bench);
        tell(&bench, "before", &());
        Self {
            words: my_words(before.lines()),
            before,
            bench,
            pull,
            joins_by_line,
            problems: Vec::new(),
        }
    }

    /// Niente se Talea si è rifiutata.
    pub async fn pull(&self) -> Option<Value> {
        let (operation, input) = &self.pull;
        self.try_call_with(operation, input.clone()).await.ok()
    }

    async fn try_call(&self, operation: &str) -> Result<Value, ErrorCode> {
        self.try_call_with(operation, json!({})).await
    }

    async fn try_call_with(&self, operation: &str, input: Value) -> Result<Value, ErrorCode> {
        let answer = self.bench.try_call(operation, input).await;
        tell(&self.bench, operation, &answer);
        answer
    }

    /// Tutto deve essere come prima di cominciare.
    pub fn compare(&mut self, moment: &str) {
        let now = Known::of(&self.bench);
        if now != self.before {
            let (gone, extra) = (self.before.without(&now), now.without(&self.before));
            let status = (&self.before.status, &now.status);
            let flags = (&self.before.flags, &now.flags);
            self.problems.push(format!(
                "{moment}: gone {gone:?}, extra {extra:?}, status {status:?}, flags {flags:?}"
            ));
        }
    }

    pub async fn abandon(&mut self) {
        if let Err(code) = self.try_call("paused.abort").await {
            self.problems.push(format!("cannot be abandoned: {code:?}"));
        }
        self.compare("abandoned");
    }

    /// Sceglie sempre la versione della stessa persona, fino alla fine.
    pub async fn choose(&mut self, author: Author) {
        for _ in 0..4 {
            if self.bench.status().await["paused"].is_null() {
                break;
            }
            let chosen = choose_everywhere(&self.bench, author).await;
            let gone_on = match chosen {
                Ok(_) => {
                    tell(&self.bench, &format!("{author:?} chosen"), &chosen);
                    match self.try_call("paused.continue").await {
                        // Tenendo solo ciò che è arrivato, del mio commit non resta nulla.
                        Ok(answer) if answer["kind"] == "unchanged" => {
                            self.try_call("paused.skip").await
                        }
                        answer => answer,
                    }
                }
                refused => refused,
            };
            if let Err(code) = gone_on {
                self.problems
                    .push(format!("{author:?}: cannot go on: {code:?}"));
                break;
            }
        }
        self.look(Some(author)).await;
    }

    /// Dopo che tutto è riuscito: le parole di tutti ci sono ancora, e si può tornare indietro.
    pub async fn look(&mut self, chosen: Option<Author>) {
        let mut missing = missing_words(&self.bench, &self.words);
        if chosen == Some(Author::Colleague) {
            missing.retain(|word| self.joins_by_line && word.ends_with(APART));
        }
        if !missing.is_empty() {
            self.problems
                .push(format!("{chosen:?}: {missing:?} are LOST"));
        }
        let theirs = match chosen {
            None => Some(THEIR_WORD.to_owned()),
            Some(Author::Both) if self.joins_by_line => Some(THEIR_WORD.to_owned()),
            Some(Author::Me) if self.joins_by_line => Some(format!("{THEIR_WORD}{APART}")),
            Some(_) => None,
        };
        if theirs.is_some_and(|word| takes_away(&self.bench, &word)) {
            let status = self.bench.test.git(&["status", "--porcelain"]);
            self.problems.push(format!(
                "{chosen:?}: my changes TAKE AWAY the work of the colleague: {status:?}"
            ));
        }
        if let Err(code) = self.try_call("undo.last").await {
            self.problems
                .push(format!("{chosen:?}: cannot be undone: {code:?}"));
        }
        self.compare(&format!("{chosen:?}, then undone"));
    }
}
