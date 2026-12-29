//! Scrive su disco gli oggetti mentre arrivano da `git cat-file --batch`, uno dopo l'altro.

use std::io::{self, Write};
use std::path::PathBuf;

use tempfile::NamedTempFile;

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::replacing::{create_beside, create_private_beside, replace};
use crate::stamps::Stamp;
use crate::work_file::set_permissions;

/// Per ogni oggetto git scrive una riga con identificatore, tipo e dimensione, poi il contenuto e un a
/// capo.
#[derive(Debug, Default)]
pub struct BatchWriter {
    expected: Vec<Expected>,
    /// Quanti sono già arrivati.
    done: usize,
    state: State,
    /// Vero se i file li deve poter leggere solo l'utente.
    is_private: bool,
    /// Primo file che non si è potuto scrivere. Gli altri arrivano comunque.
    failure: Option<GitError>,
}

#[derive(Debug)]
struct Expected {
    object: ObjectId,
    file: PathBuf,
    is_executable: bool,
    /// Quando è stato scritto il file da sostituire.
    seen: Stamp,
}

#[derive(Debug)]
enum State {
    Header(Vec<u8>),
    Content {
        /// Manca se non c'è modo di scriverlo: il contenuto va comunque letto, per arrivare al prossimo.
        file: Option<NamedTempFile>,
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
    pub fn private() -> Self {
        Self {
            is_private: true,
            ..Self::default()
        }
    }

    pub fn expect(&mut self, object: ObjectId, file: PathBuf, is_executable: bool, seen: Stamp) {
        self.expected.push(Expected {
            object,
            file,
            is_executable,
            seen,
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
                        self.close_if_complete();
                    }
                }
                State::Content { file, left } => {
                    let (content, rest) = part.split_at(part.len().min(*left));
                    *left -= content.len();
                    part = rest;
                    if let Some(open) = file
                        && let Err(error) = open.write_all(content)
                    {
                        *file = None;
                        self.fail(error);
                    }
                    self.close_if_complete();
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
        if self.done != self.expected.len() {
            return Err(unexpected("some files did not arrive"));
        }
        self.failure.map_or(Ok(()), Err)
    }

    /// Ricorda perché non si è potuto scrivere il file in arrivo.
    fn fail(&mut self, error: io::Error) {
        let Some(expected) = self.expected.get(self.done) else {
            return;
        };
        let failure = GitError::file(&expected.file, error);
        self.failure.get_or_insert(failure);
    }

    /// Prepara il file che riceverà l'oggetto annunciato, accanto a quello da sostituire.
    fn open(&mut self) -> Result<State, GitError> {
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
        let created = if self.is_private {
            create_private_beside(folder)
        } else {
            create_beside(folder)
        };
        let file = match created {
            Ok(file) => Some(file),
            Err(error) => {
                self.fail(error);
                None
            }
        };
        Ok(State::Content { file, left })
    }

    fn close_if_complete(&mut self) {
        if !matches!(self.state, State::Content { left: 0, .. }) {
            return;
        }
        let complete = std::mem::replace(&mut self.state, State::Newline);
        if let State::Content {
            file: Some(file), ..
        } = complete
        {
            let expected = &self.expected[self.done];
            let permitted = set_permissions(file.as_file(), expected.is_executable)
                .map_err(|error| GitError::file(&expected.file, error));
            let written = permitted.and_then(|()| replace(&expected.file, expected.seen, file));
            if let Err(error) = written {
                self.failure.get_or_insert(error);
            }
        }
        self.done += 1;
    }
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
    use crate::error::GitError;
    use crate::object_id::ObjectId;
    use crate::stamps::read_stamp;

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
                writer.expect(object, folder.path().join(index.to_string()), false, None);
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

    /// Succede su Windows, quando un altro programma tiene aperto uno dei file.
    #[test]
    fn a_file_that_cannot_be_written_does_not_stop_the_others() {
        let folder = tempfile::tempdir().unwrap();
        let object = ObjectId::parse(&"a1".repeat(20)).unwrap();
        let mut writer = BatchWriter::default();
        // Al posto del secondo c'è una cartella con qualcosa dentro.
        std::fs::create_dir_all(folder.path().join("b/inside")).unwrap();
        for name in ["a", "b", "missing folder/c", "d"] {
            let file = folder.path().join(name);
            let seen = read_stamp(&file);
            writer.expect(object, file, false, seen);
        }
        let answer = format!("{object} blob 2\nx\n\n").repeat(4);
        writer.receive(answer.as_bytes()).unwrap();
        let failure = writer.finish().unwrap_err();
        assert!(matches!(failure, GitError::File { file, .. } if file.ends_with("b")));
        for name in ["a", "d"] {
            assert_eq!(std::fs::read(folder.path().join(name)).unwrap(), b"x\n");
        }
    }

    #[test]
    fn a_file_saved_in_the_meantime_is_not_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let object = ObjectId::parse(&"a1".repeat(20)).unwrap();
        let file = folder.path().join("a");
        let mut writer = BatchWriter::default();
        writer.expect(object, file.clone(), false, None);
        std::fs::write(&file, "just saved").unwrap();
        let answer = format!("{object} blob 2\nx\n\n");
        writer.receive(answer.as_bytes()).unwrap();
        assert!(matches!(writer.finish(), Err(GitError::Outdated { .. })));
        assert_eq!(std::fs::read(&file).unwrap(), b"just saved");
    }

    #[test]
    fn a_missing_object_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let object = ObjectId::parse(&"a1".repeat(20)).unwrap();
        let mut writer = BatchWriter::default();
        writer.expect(object, folder.path().join("a"), false, None);
        let answer = format!("{object} missing\n");
        assert!(writer.receive(answer.as_bytes()).is_err());
        assert!(writer.finish().is_err());
    }
}
