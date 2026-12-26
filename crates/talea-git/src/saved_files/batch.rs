//! Scrive su disco gli oggetti mentre arrivano da `git cat-file --batch`, uno dopo l'altro.

use std::io::Write;
use std::path::PathBuf;

use tempfile::NamedTempFile;

use crate::error::GitError;
use crate::object_id::ObjectId;

/// Per ogni oggetto git scrive una riga con identificatore, tipo e dimensione, poi il contenuto e un a
/// capo.
#[derive(Debug, Default)]
pub struct BatchWriter {
    expected: Vec<Expected>,
    /// Quanti sono già stati scritti.
    done: usize,
    state: State,
}

#[derive(Debug)]
struct Expected {
    object: ObjectId,
    file: PathBuf,
    is_executable: bool,
}

#[derive(Debug)]
enum State {
    Header(Vec<u8>),
    Content {
        file: NamedTempFile,
        left: usize,
    },
    /// Resta l'a capo dopo il contenuto.
    Newline,
}

impl Default for State {
    fn default() -> Self {
        Self::Header(Vec::new())
    }
}

impl BatchWriter {
    pub fn expect(&mut self, object: ObjectId, file: PathBuf, is_executable: bool) {
        self.expected.push(Expected {
            object,
            file,
            is_executable,
        });
    }

    pub fn is_empty(&self) -> bool {
        self.expected.is_empty()
    }

    /// Ciò che va chiesto a git, nell'ordine in cui arriveranno le risposte.
    pub fn request(&self) -> String {
        let objects = self.expected.iter().map(|file| file.object.to_string());
        let mut request = objects.collect::<Vec<_>>().join("\n");
        request.push('\n');
        request
    }

    pub fn receive(&mut self, mut part: &[u8]) -> Result<(), GitError> {
        while !part.is_empty() {
            match &mut self.state {
                State::Header(line) => {
                    let end = part.iter().position(|byte| *byte == b'\n');
                    line.extend_from_slice(&part[..end.unwrap_or(part.len())]);
                    part = end.map_or(&[], |end| &part[end + 1..]);
                    if end.is_some() {
                        self.state = self.open()?;
                        self.close_if_complete()?;
                    }
                }
                State::Content { file, left } => {
                    let (content, rest) = part.split_at(part.len().min(*left));
                    let path = file.path().to_owned();
                    file.write_all(content)
                        .map_err(|error| GitError::file(&path, error))?;
                    *left -= content.len();
                    part = rest;
                    self.close_if_complete()?;
                }
                State::Newline => {
                    part = &part[1..];
                    self.state = State::default();
                }
            }
        }
        Ok(())
    }

    pub fn finish(self) -> Result<(), GitError> {
        if self.done == self.expected.len() {
            Ok(())
        } else {
            Err(unexpected("some files did not arrive"))
        }
    }

    /// Prepara il file che riceverà l'oggetto annunciato, accanto a quello da sostituire.
    fn open(&self) -> Result<State, GitError> {
        let State::Header(line) = &self.state else {
            return Err(unexpected("the content of a file was cut"));
        };
        let line = String::from_utf8_lossy(line);
        let expected = self.expected.get(self.done);
        let announced = expected.filter(|file| line.starts_with(&file.object.to_string()));
        let size = line.rsplit(' ').next().and_then(|size| size.parse().ok());
        let (Some(expected), Some(left)) = (announced, size) else {
            return Err(unexpected(&format!("unexpected object {line:?}")));
        };
        let folder = expected.file.parent().unwrap_or(&expected.file);
        let file = NamedTempFile::new_in(folder).map_err(|error| GitError::file(folder, error))?;
        Ok(State::Content { file, left })
    }

    fn close_if_complete(&mut self) -> Result<(), GitError> {
        if !matches!(self.state, State::Content { left: 0, .. }) {
            return Ok(());
        }
        if let State::Content { file, .. } = std::mem::replace(&mut self.state, State::Newline) {
            let expected = &self.expected[self.done];
            set_permissions(&file, expected.is_executable)
                .and_then(|()| file.persist(&expected.file).map_err(|error| error.error))
                .map_err(|error| GitError::file(&expected.file, error))?;
            self.done += 1;
        }
        Ok(())
    }
}

/// Un file temporaneo lo può leggere solo l'utente: quello definitivo torna come lo creerebbe git.
#[cfg(unix)]
fn set_permissions(file: &NamedTempFile, is_executable: bool) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if is_executable { 0o755 } else { 0o644 };
    let permissions = std::fs::Permissions::from_mode(mode);
    file.as_file().set_permissions(permissions)
}

/// Su Windows non c'è nulla da impostare: la firma è quella che serve altrove.
#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps)]
fn set_permissions(_: &NamedTempFile, _: bool) -> std::io::Result<()> {
    Ok(())
}

fn unexpected(reason: &str) -> GitError {
    GitError::InvalidOutput {
        command: "cat-file",
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::BatchWriter;
    use crate::object_id::ObjectId;

    /// L'output arriva a pezzi qualsiasi, anche nel mezzo di un'intestazione.
    #[test]
    fn files_are_written_however_the_answer_is_split() {
        let object = ObjectId::parse(&"a1".repeat(20)).unwrap();
        let contents: [&[u8]; 3] = [b"first\n", b"", b"\0\xff\nlast"];
        let mut answer = Vec::new();
        for content in contents {
            answer.extend(format!("{object} blob {}\n", content.len()).into_bytes());
            answer.extend(content);
            answer.push(b'\n');
        }
        for size in 1..answer.len() {
            let folder = tempfile::tempdir().unwrap();
            let mut writer = BatchWriter::default();
            for index in 0..contents.len() {
                writer.expect(object, folder.path().join(index.to_string()), false);
            }
            for part in answer.chunks(size) {
                writer.receive(part).unwrap();
            }
            writer.finish().unwrap();
            for (index, content) in contents.iter().enumerate() {
                let written = std::fs::read(folder.path().join(index.to_string()));
                assert_eq!(written.unwrap(), *content);
            }
        }
    }

    #[test]
    fn a_missing_object_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let object = ObjectId::parse(&"a1".repeat(20)).unwrap();
        let mut writer = BatchWriter::default();
        writer.expect(object, folder.path().join("a"), false);
        let answer = format!("{object} missing\n");
        assert!(writer.receive(answer.as_bytes()).is_err());
        assert!(writer.finish().is_err());
    }
}
