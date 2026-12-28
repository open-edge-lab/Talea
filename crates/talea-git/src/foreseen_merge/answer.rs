//! Risposta di `git merge-tree -z`. Si legge a byte: nel nome di un file ci può essere qualsiasi cosa.

use std::collections::BTreeSet;

use crate::object_id::ObjectId;

/// File in conflitto, con le loro versioni.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Conflicts {
    names: BTreeSet<Vec<u8>>,
    /// `<modo> <oggetto> <versione>`, un tab e il nome.
    versions: Vec<Vec<u8>>,
}

impl Conflicts {
    /// Per `git update-index --index-info`: prima si toglie ciò che c'è, con un oggetto di soli zeri, poi si aggiungono
    /// le versioni.
    pub fn as_stage(&self, nothing: &str) -> Vec<u8> {
        let removal = format!("0 {nothing}\t").into_bytes();
        let removed = self.names.iter().map(|name| [&removal, &**name].concat());
        let lines = removed.chain(self.versions.iter().cloned());
        lines.flat_map(ended_by_zero).collect()
    }

    /// Solo i nomi, separati da uno zero.
    pub fn as_list(&self) -> Vec<u8> {
        self.names.iter().cloned().flat_map(ended_by_zero).collect()
    }

    /// Vero se le versioni sono le stesse, qualunque nome abbiano i file.
    pub fn are_between_same_versions(&self, other: &Self) -> bool {
        let versions = |conflicts: &Self| {
            let lines = conflicts.versions.iter();
            let mut versions: Vec<_> = lines.map(|line| without_name(line).to_vec()).collect();
            versions.sort_unstable();
            versions
        };
        versions(self) == versions(other)
    }

    /// Nomi come li mostra Talea: ciò che non è testo si perde.
    pub fn readable_names(&self) -> BTreeSet<String> {
        let names = self.names.iter();
        names
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect()
    }
}

/// Ciò che precede il tab: modo, oggetto e versione.
fn without_name(line: &[u8]) -> &[u8] {
    line.split(|byte| *byte == b'\t').next().unwrap_or(line)
}

fn ended_by_zero(mut line: Vec<u8>) -> Vec<u8> {
    line.push(0);
    line
}

/// Ciò che git ha calcolato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    /// Vero se il commit si può creare subito.
    pub is_clean: bool,
    /// Tutti i file, anche quelli in conflitto, con i segni delle due versioni.
    pub tree: ObjectId,
    pub conflicts: Conflicts,
    /// Ciò che racconta mentre unisce, come `CONFLICT (content): Merge conflict in a.txt`.
    pub messages: String,
    /// Vero se dei file sono finiti in una cartella che uno dei due branch ha rinominato.
    pub follows_folders: bool,
}

impl Merged {
    pub fn parse(is_clean: bool, output: &[u8]) -> Option<Self> {
        let mut fields = output.split(|byte| *byte == 0);
        let tree = ObjectId::parse(std::str::from_utf8(fields.next()?).ok()?)?;
        let mut conflicts = Conflicts::default();
        for field in fields.by_ref().take_while(|field| !field.is_empty()) {
            let tab = field.iter().position(|byte| *byte == b'\t')?;
            conflicts.names.insert(field[tab + 1..].to_vec());
            conflicts.versions.push(field.to_vec());
        }
        let messages = read_messages(fields);
        let is_about_folders = |message: &Message| message.kind.contains("directory rename");
        Some(Self {
            is_clean,
            tree,
            conflicts,
            follows_folders: messages.iter().any(is_about_folders),
            messages: messages.into_iter().map(|message| message.text).collect(),
        })
    }
}

struct Message {
    kind: String,
    text: String,
}

/// Per ogni messaggio: quanti file riguarda, i loro nomi, il tipo e il testo.
fn read_messages<'a>(fields: impl Iterator<Item = &'a [u8]>) -> Vec<Message> {
    let mut fields = fields.map(|field| String::from_utf8_lossy(field).into_owned());
    let mut messages = Vec::new();
    while let Some(Ok(count)) = fields.next().map(|field| field.parse::<usize>()) {
        let mut rest = fields.by_ref().skip(count);
        let (Some(kind), Some(text)) = (rest.next(), rest.next()) else {
            break;
        };
        messages.push(Message { kind, text });
    }
    messages
}

#[cfg(test)]
mod tests {
    use super::Merged;

    #[test]
    fn names_that_are_not_text_stay_as_they_are() {
        let object = "a1".repeat(20);
        let mut output = format!("{object}\0").into_bytes();
        for version in 1..=3 {
            output.extend(format!("100644 {object} {version}\tcaf").bytes());
            output.extend(b"\xe9.txt\0");
        }
        output.extend(b"\0");
        output.extend(b"1\0caf\xe9.txt\0Auto-merging\0Auto-merging it\n\0");
        output.extend(b"1\0a\0CONFLICT (directory rename split)\0CONFLICT (split)\n\0");
        let merged = Merged::parse(false, &output).unwrap();
        assert_eq!(merged.messages, "Auto-merging it\nCONFLICT (split)\n");
        assert!(merged.follows_folders);
        assert_eq!(merged.conflicts.as_list(), b"caf\xe9.txt\0");
        let stage = merged.conflicts.as_stage("00");
        let lines: Vec<_> = stage.split(|byte| *byte == 0).collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0], b"0 00\tcaf\xe9.txt");
        assert!(lines[1].ends_with(b" 1\tcaf\xe9.txt"));
        assert_eq!(Merged::parse(true, b"fatal"), None);
    }
}
