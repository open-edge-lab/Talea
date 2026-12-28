//! Che cosa chiede ssh, ricavato dal testo che mostrerebbe in un terminale.
//!
//! Il testo può averlo scritto il server a cui ci si collega, o chi ha scelto l'indirizzo: ssh ci mette il nome utente.
//! Per questo non apre mai un account che Talea conosce, e si riconosce solo se è identico, dall'inizio alla fine, a
//! una frase di ssh. Tutto il resto si mostra com'è scritto. OpenSSH dalla 8.5 (marzo 2021) mette da chi viene davanti
//! alle frasi del server: con quelli più vecchi si possono ancora scambiare per le sue.

#[cfg(test)]
mod tests;

use talea_core::QuestionAbout;

pub fn question_in(text: &str) -> QuestionAbout {
    let known = passphrase_in(text).or_else(|| unknown_server_in(text));
    known.unwrap_or_else(|| QuestionAbout::Other {
        text: text.trim().to_owned(),
    })
}

/// `Enter passphrase for key '/home/me/.ssh/id_ed25519': `. Quella di una password finisce con `'s password: `.
fn passphrase_in(text: &str) -> Option<QuestionAbout> {
    let key = text.strip_prefix("Enter passphrase for key '")?;
    let key = key.trim_end().strip_suffix("':")?;
    // Un percorso può contenere un apice, ma una frase che ne contiene altri può averla composta qualcuno.
    (!key.contains('\'')).then(|| QuestionAbout::Passphrase {
        key: key.to_owned(),
    })
}

fn unknown_server_in(text: &str) -> Option<QuestionAbout> {
    let rest = text.strip_prefix("The authenticity of host '")?;
    let text = text.trim_end();
    let endings = ["(yes/no)?", "(yes/no/[fingerprint])?"];
    let is_whole = endings.iter().any(|ending| text.ends_with(ending));
    let (server, rest) = rest.split_once("' can't be established")?;
    if !is_whole || !server.is_ascii() || server.contains('\'') {
        return None;
    }
    // `ED25519 key fingerprint is SHA256:…`, senza il punto finale.
    let words = rest.split_whitespace();
    let mut fingerprints = words.filter(|word| word.starts_with("SHA256:"));
    let fingerprint = fingerprints.next().unwrap_or_default();
    Some(QuestionAbout::UnknownServer {
        server: server.to_owned(),
        fingerprint: fingerprint.trim_end_matches('.').to_owned(),
    })
}
