//! Un comando come lo si legge: senza password, e senza riempire la memoria.

use std::ffi::OsString;

use crate::text::without_terminal_codes;

/// Lunghezza totale degli argomenti, e altrettanto per i nomi dei file. Alcuni comandi ne ricevono molti di più.
const LONGEST_LIST: usize = 2000;
/// Di un elenco di file bastano i primi: quanti sono lo dice il numero.
const MOST_FILES: usize = 20;
/// Di una risposta conta la fine, dove di solito c'è il motivo di un rifiuto.
const LONGEST_ANSWER: usize = 4000;
const CUT: &str = "…";

/// Opzioni con cui git riceve un elenco di file, invece che negli argomenti: una dopo l'altra, in quest'ordine.
const FILES_APART: [[&str; 2]; 2] = [
    ["--pathspec-from-file=-", "--pathspec-file-nul"],
    ["-z", "--stdin"],
];

/// La strategia con cui Talea applica un'unione già calcolata: dal terminale quel nome non vorrebbe dire nulla.
const OWN_STRATEGY: &str = "--strategy=talea";

/// File ricevuti a parte.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct FileNames {
    pub first: Vec<String>,
    pub count: usize,
}

/// Separa gli argomenti dai file che il comando riceve a parte.
pub fn file_names(arguments: &[OsString], input: &[u8]) -> (Vec<String>, FileNames) {
    // Dopo `--` ci sono solo nomi, e un file può chiamarsi come un'opzione.
    let options = arguments.iter().take_while(|argument| *argument != "--");
    let options: Vec<_> = options.map(|argument| argument.to_string_lossy()).collect();
    let mut known = FILES_APART.iter();
    let apart = known.find(|apart| options.windows(2).any(|pair| pair == **apart));
    let names = arguments.iter().map(|argument| argument.to_string_lossy());
    let names = names.skip(options.len());
    let is_internal =
        |option: &str| apart.is_some_and(|apart| apart.contains(&option)) || option == OWN_STRATEGY;
    let options = options.iter().filter(|option| !is_internal(option));
    let options = options.cloned();
    let texts = options.chain(names).map(|text| without_passwords(&text));
    let all = texts.clone().count();
    let mut shown = short_list(texts);
    if shown.len() < all {
        shown.push(CUT.to_owned());
    }
    if apart.is_none() {
        return (shown, FileNames::default());
    }
    let input = String::from_utf8_lossy(input);
    let files = input.split_terminator('\0').map(str::to_owned);
    let names = FileNames {
        count: files.clone().count(),
        first: short_list(files.take(MOST_FILES)),
    };
    (shown, names)
}

/// I primi testi, finché insieme restano corti.
fn short_list(texts: impl Iterator<Item = String>) -> Vec<String> {
    let mut length = 0;
    let texts = texts.take_while(|text| {
        length += text.len();
        length <= LONGEST_LIST
    });
    texts.collect()
}

/// La fine di una risposta, senza colori e senza password.
pub fn readable(answer: &str) -> String {
    let answer = without_passwords(&without_terminal_codes(answer));
    let start = answer.ceil_char_boundary(answer.len().saturating_sub(LONGEST_ANSWER));
    if start == 0 {
        answer
    } else {
        format!("{CUT}{}", &answer[start..])
    }
}

/// Nasconde nome e password dagli indirizzi, come `https://nome:password@server`. Un token può stare anche da solo, al
/// posto del nome; quello di `ssh://git@server` invece non è un segreto.
pub fn without_passwords(text: &str) -> String {
    const SCHEME_END: &str = "://";
    let mut safe = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find(SCHEME_END) {
        let (before, after) = rest.split_at(found + SCHEME_END.len());
        safe.push_str(before);
        // Una password può contenere anche delle virgolette.
        let is_end = |character: char| character.is_whitespace() || character == '/';
        let address = &after[..after.find(is_end).unwrap_or(after.len())];
        rest = after;
        if let Some((user, _)) = address.rsplit_once('@') {
            let is_secret = user.contains(':') || !before.ends_with("ssh://");
            if is_secret {
                safe.push_str("***");
                rest = &after[user.len()..];
            }
        }
    }
    safe.push_str(rest);
    safe
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::{FileNames, LONGEST_ANSWER, file_names, readable, without_passwords};

    #[test]
    fn passwords_and_tokens_are_hidden() {
        for (text, safe) in [
            (
                "https://me:secret@example.com/a.git",
                "https://***@example.com/a.git",
            ),
            (
                "https://ghp_token@example.com/a",
                "https://***@example.com/a",
            ),
            ("https://me:p@ss@example.com", "https://***@example.com"),
            (
                "'https://me:it's\\\"<>@example.com'",
                "'https://***@example.com'",
            ),
            ("ssh://git@example.com/a.git", "ssh://git@example.com/a.git"),
            ("ssh://git:secret@example.com/a", "ssh://***@example.com/a"),
            ("https://example.com/@me", "https://example.com/@me"),
            ("git@example.com:me/a.git", "git@example.com:me/a.git"),
            (
                "unable to access 'https://a:b@c/': 403, see http://x:y@z",
                "unable to access 'https://***@c/': 403, see http://***@z",
            ),
            ("topic", "topic"),
            ("://", "://"),
        ] {
            assert_eq!(without_passwords(text), safe);
        }
    }

    #[test]
    fn files_received_apart_are_told_from_the_options() {
        let arguments = ["--quiet", "--pathspec-from-file=-", "--pathspec-file-nul"];
        let arguments = arguments.map(OsString::from);
        let (shown, files) = file_names(&arguments, "a b.txt\0c.txt".as_bytes());
        assert_eq!(shown, ["--quiet"]);
        let expected = FileNames {
            first: vec!["a b.txt".to_owned(), "c.txt".to_owned()],
            count: 2,
        };
        assert_eq!(files, expected);
        // Altri comandi hanno un modo tutto loro.
        let arguments = ["--index", "-z", "--stdin"].map(OsString::from);
        let (shown, files) = file_names(&arguments, b"a.txt\0b.txt");
        assert_eq!(shown, ["--index"]);
        assert_eq!(files.count, 2);
        // Qui arrivano dei commit, e i nomi li separa solo la risposta.
        let arguments = ["--stdin", "--name-only", "-z"].map(OsString::from);
        let (shown, files) = file_names(&arguments, b"abc\n");
        assert_eq!(shown, ["--stdin", "--name-only", "-z"]);
        assert_eq!(files.count, 0);
        let named_like_one = ["-z", "--", "--pathspec-from-file=-", "a.txt"].map(OsString::from);
        let (shown, files) = file_names(&named_like_one, b"commit message");
        assert_eq!(shown, ["-z", "--", "--pathspec-from-file=-", "a.txt"]);
        assert_eq!(files, FileNames::default());
        // Gli altri dati non sono nomi di file.
        let (_, files) = file_names(&[], b"commit message");
        assert_eq!(files, FileNames::default());
    }

    #[test]
    fn long_texts_are_cut() {
        let many = vec![OsString::from("a".repeat(900)); 3];
        let (shown, _) = file_names(&many, b"");
        assert_eq!(shown.len(), 3);
        assert_eq!(shown[2], "…");
        let answer = format!("{}è la fine", "è".repeat(LONGEST_ANSWER));
        let shown = readable(&answer);
        assert!(shown.starts_with('…') && shown.ends_with("è la fine"));
        assert!(shown.len() <= LONGEST_ANSWER + "…".len());
        assert_eq!(readable("\u{1b}[31mshort\u{1b}[0m"), "short");
    }
}
