//! Appunto fra i dati di git: come l'utente ha risolto i conflitti dell'operazione in corso.
//!
//! Scegliendo una parte si tiene anche ciò che l'altra ha cambiato altrove nello stesso file. Il risultato non è
//! nessuna delle due versioni, e dallo stage non si capirebbe se è una scelta o se qualcuno lo ha scritto a mano.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::PathBuf;

use talea_core::{RepositoryLayout, Resolution};
use tempfile::NamedTempFile;

use crate::object_id::ObjectId;
use crate::registered::Registered;
use crate::staged_file::{Entry, OURS, THEIRS};

const NAME: &str = "talea-chosen-versions";
/// Al posto di un contenuto, se il file manca.
const NOTHING: &str = "-";
/// Decine di migliaia di conflitti: oltre non lo ha scritto Talea.
const LONGEST_BYTES: u64 = 16 * 1024 * 1024;

/// Come è stato risolto un conflitto.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Choice {
    resolution: Resolution,
    /// Le versioni fra cui si è scelto. Se sono altre, è un altro conflitto.
    versions: [Option<ObjectId>; 2],
    /// Ciò che è finito in stage.
    result: Option<ObjectId>,
}

/// Le scelte fatte con Talea, per nome del file.
#[derive(Debug, Default)]
pub struct ChosenVersions(BTreeMap<String, Choice>);

impl ChosenVersions {
    /// Se l'appunto manca, o non si capisce, nessuna: ciò che c'è nei file sembrerà scritto a mano, e si conserva.
    pub fn read(repository: &RepositoryLayout) -> Self {
        let mut text = String::new();
        let read = std::fs::File::open(place(repository))
            .and_then(|file| file.take(LONGEST_BYTES).read_to_string(&mut text));
        if read.is_err() {
            return Self::default();
        }
        Self(text.split_terminator('\0').filter_map(parse).collect())
    }

    /// Come è stato risolto questo conflitto, se in stage c'è ancora ciò che ne è venuto fuori.
    pub(crate) fn resolution_of(
        &self,
        path: &str,
        conflict: &[Entry],
        staged: Option<&Entry>,
    ) -> Option<Resolution> {
        let known = self.0.get(path)?;
        let is_same = known.versions == versions_of(conflict)
            && known.result == staged.map(|entry| entry.object);
        is_same.then_some(known.resolution)
    }

    /// Vero se in un file c'è ancora ciò che ne è venuto fuori scegliendo una versione, o segnandolo come risolto.
    /// `registered` è il suo contenuto di adesso.
    pub fn is_still(&self, path: &str, registered: Option<&Registered>) -> bool {
        let choice = self.0.get(path);
        choice.is_some_and(|choice| choice.result == registered.map(|it| it.object))
    }

    /// Ciò che è venuto fuori scegliendo una delle due versioni.
    pub(crate) fn chosen(&self) -> impl Iterator<Item = ObjectId> {
        let choices = self.0.values();
        let chosen = choices.filter(|choice| choice.resolution != Resolution::Edited);
        chosen.filter_map(|choice| choice.result)
    }

    /// Da chiamare quando in stage c'è già il risultato. Se non si riesce a scriverlo, al più resterà uno stash di
    /// troppo.
    pub(crate) fn remember(
        mut self,
        repository: &RepositoryLayout,
        path: &str,
        conflict: &[Entry],
        (resolution, result): (Resolution, Option<ObjectId>),
    ) {
        let versions = versions_of(conflict);
        let choice = Choice {
            resolution,
            versions,
            result,
        };
        self.0.insert(path.to_owned(), choice);
        if let Err(error) = self.write(repository) {
            tracing::warn!(%error, "a chosen version will look written by hand");
        }
    }

    fn write(&self, repository: &RepositoryLayout) -> std::io::Result<()> {
        #[cfg(feature = "faults")]
        crate::faults::before_writing()?;
        let mut file = NamedTempFile::new_in(repository.git_dir())?;
        for (path, choice) in &self.0 {
            file.write_all(choice.describe(path).as_bytes())?;
        }
        // Sostituisce il file, senza scriverci dentro: potrebbe essere un collegamento.
        file.persist(place(repository))?;
        Ok(())
    }
}

/// Da chiamare quando l'operazione è finita.
pub fn forget_chosen_versions(repository: &RepositoryLayout) {
    if let Err(error) = crate::work_file::remove(&place(repository)) {
        tracing::warn!(%error, "the note about the chosen versions was not removed");
    }
}

fn place(repository: &RepositoryLayout) -> PathBuf {
    repository.git_dir().join(NAME)
}

fn versions_of(conflict: &[Entry]) -> [Option<ObjectId>; 2] {
    [OURS, THEIRS].map(|version| {
        let mut entries = conflict.iter();
        let entry = entries.find(|entry| entry.version == version);
        entry.map(|entry| entry.object)
    })
}

impl Choice {
    fn describe(&self, path: &str) -> String {
        let resolution = match self.resolution {
            Resolution::Ours => "ours",
            Resolution::Theirs => "theirs",
            Resolution::Edited => "edited",
        };
        let [ours, theirs] = self.versions;
        let objects = [ours, theirs, self.result]
            .map(|object| object.map_or_else(|| NOTHING.to_owned(), |object| object.to_string()));
        format!("{resolution} {} {path}\0", objects.join(" "))
    }
}

/// Come lo scrive [`Choice::describe`].
fn parse(text: &str) -> Option<(String, Choice)> {
    let mut parts = text.splitn(5, ' ');
    let resolution = match parts.next()? {
        "ours" => Resolution::Ours,
        "theirs" => Resolution::Theirs,
        "edited" => Resolution::Edited,
        _ => return None,
    };
    let mut object = || match parts.next()? {
        NOTHING => Some(None),
        object => ObjectId::parse(object).map(Some),
    };
    let versions = [object()?, object()?];
    let result = object()?;
    let choice = Choice {
        resolution,
        versions,
        result,
    };
    Some((parts.next()?.to_owned(), choice))
}

#[cfg(test)]
mod tests {
    use talea_core::Resolution;

    use super::{Choice, parse};
    use crate::object_id::ObjectId;

    #[test]
    fn only_what_talea_wrote_is_understood() {
        let object = |digits: &str| ObjectId::parse(&digits.repeat(20));
        let choice = Choice {
            resolution: Resolution::Theirs,
            versions: [None, object("b2")],
            result: object("c3"),
        };
        let written = choice.describe("a folder/a file.txt");
        let text = written.strip_suffix('\0').unwrap();
        let known = Some(("a folder/a file.txt".to_owned(), choice));
        assert_eq!(parse(text), known);
        for other in ["", "ours", "mine - - - a.txt", "ours - - a.txt"] {
            assert_eq!(parse(other), None, "{other}");
        }
    }
}
