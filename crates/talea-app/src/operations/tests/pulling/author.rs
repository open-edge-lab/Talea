//! Che cosa si tiene dove due versioni non possono stare insieme.

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::chance::joined_by_hand;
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

/// In ogni file in conflitto tiene la versione della stessa persona, o di tutte e due. Restituisce i file che ha composto
/// riga per riga: gli altri li ha scelti interi.
pub async fn choose_everywhere(bench: &Bench, author: Author) -> Result<Value, ErrorCode> {
    // Anche questa lettura può non riuscire: l'utente se lo sente dire, e non sceglie nulla.
    let status = bench.try_call("repo.status", json!({})).await?;
    let sides = author.sides(&status["paused"]);
    let mut composed = Vec::new();
    for file in status["conflicted"].as_array().unwrap() {
        let path = &file["path"];
        if author == Author::Both {
            let read = bench.try_call("conflict.read", json!({ "path": path }));
            let read = read.await?;
            // Lo dice anche l'editor, e chi ci ha scritto non ci salva sopra. Se Talea non lo dicesse, qui sparirebbe.
            let name = path.as_str().unwrap();
            if read["isWrittenByHand"] == true && joined_by_hand(bench, name).await? {
                composed.push(path.clone());
                continue;
            }
            if read["kind"] == "text" {
                let text = compose(&read, sides);
                let input = json!({ "path": path, "text": text, "version": read["version"] });
                bench.try_call("conflict.write", input).await?;
                composed.push(path.clone());
                continue;
            }
        }
        let input = json!({ "path": path, "side": sides[0] });
        bench.try_call("conflict.choose", input).await?;
    }
    Ok(Value::Array(composed))
}
