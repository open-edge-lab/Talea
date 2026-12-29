//! Identificatori del contenuto dei file, calcolati da git.

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::Git;

const HASH: &str = "hash-object";

/// Se tenere il contenuto, per poterlo riscrivere, o solo riconoscerlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Keep,
    Recognise,
}

/// Identificatori dei file indicati, nello stesso ordine. Contano i byte, senza passare dai filtri. I nomi
/// partono dalla cartella di lavoro, o sono percorsi completi.
pub async fn hash_files(
    git: &Git,
    repository: &RepositoryLayout,
    names: &[String],
    purpose: Purpose,
) -> Result<Vec<ObjectId>, GitError> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let keep = (purpose == Purpose::Keep).then_some("-w");
    let arguments = ["--no-filters", "--stdin-paths"].into_iter().chain(keep);
    let names: Vec<_> = names.iter().map(|name| quoted(name)).collect();
    let output = git
        .reading(repository, HASH, arguments)
        .about(names.join("\n").into_bytes())
        .output()
        .await?;
    parse(&output, names.len())
}

/// Registra un contenuto fra gli oggetti di git, così com'è.
pub async fn store_content(
    git: &Git,
    repository: &RepositoryLayout,
    content: Vec<u8>,
) -> Result<ObjectId, GitError> {
    let reading = git.reading(repository, HASH, ["-w", "--stdin"]);
    let output = reading.about(content).output().await?;
    let mut objects = parse(&output, 1)?;
    objects.pop().ok_or_else(|| GitError::InvalidOutput {
        command: HASH,
        reason: "no identifier".to_owned(),
    })
}

/// Come [`hash_files`], ma con i filtri: i file come li registrerebbe git. Su Windows possono cambiare anche i
/// fine riga.
pub async fn hash_as_registered(
    git: &Git,
    repository: &RepositoryLayout,
    names: &[String],
    purpose: Purpose,
) -> Result<Vec<ObjectId>, GitError> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let keep = (purpose == Purpose::Keep).then_some("-w");
    let arguments = ["--stdin-paths"].into_iter().chain(keep);
    let reading = git.reading(repository, HASH, arguments);
    let input = names.iter().map(|name| quoted(name)).collect::<Vec<_>>();
    let reading = reading.about(input.join("\n").into_bytes());
    let output = reading.of_work_files().output().await?;
    parse(&output, names.len())
}

fn parse(output: &[u8], expected: usize) -> Result<Vec<ObjectId>, GitError> {
    let output = String::from_utf8_lossy(output);
    let objects: Option<Vec<_>> = output.lines().map(ObjectId::parse).collect();
    objects
        .filter(|objects| objects.len() == expected)
        .ok_or_else(|| GitError::InvalidOutput {
            command: HASH,
            reason: format!("unexpected answer {output:?}"),
        })
}

/// Un nome per riga: quelli con caratteri che confonderebbero git vanno fra virgolette.
fn quoted(name: &str) -> String {
    if !name.starts_with('"') && !name.contains(['\n', '\r']) {
        return name.to_owned();
    }
    let mut quoted = String::from('"');
    for character in name.chars() {
        match character {
            '"' | '\\' => quoted.extend(['\\', character]),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::quoted;

    #[test]
    fn only_confusing_names_are_quoted() {
        for plain in ["a b.txt", "però 🌱", "a\\b", "a\"b"] {
            assert_eq!(quoted(plain), plain);
        }
        assert_eq!(quoted("\"a\\b"), r#""\"a\\b""#);
        assert_eq!(quoted("a\nb"), r#""a\nb""#);
    }
}
