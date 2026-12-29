//! File di cui la versione di prima è nel cestino: conteneva qualcosa che git non registra.
//!
//! L'utente lo saprà quando l'operazione è finita. Nel frattempo può essersi fermata sui conflitti, e Talea può essersi
//! chiusa: l'elenco sta fra i dati di git, e quasi sempre non c'è.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use talea_core::{ChosenFiles, RepositoryLayout, RepositoryPath};
use talea_git::{ChangingGit, Purpose, SavedFiles};
use tempfile::NamedTempFile;

const NAME: &str = "talea-kept-in-trash";

/// Più di così non lo ha scritto Talea.
const LONGEST_BYTES: u64 = 1024 * 1024;

/// Fra un file e l'altro. È il solo carattere che nessun sistema ammette in un nome.
const SEPARATOR: &str = "\0";

/// Una copia, e con che cosa se ne riconosce il contenuto: se il file è tornato identico non c'è nulla da dire.
pub type Copy = (RepositoryPath, String);

#[derive(Debug, Clone, Copy)]
pub struct KeptInTrash<'a> {
    git: &'a ChangingGit,
    layout: &'a RepositoryLayout,
}

impl<'a> KeptInTrash<'a> {
    pub fn new(git: &'a ChangingGit, layout: &'a RepositoryLayout) -> Self {
        Self { git, layout }
    }

    pub fn copies(self) -> BTreeSet<Copy> {
        let Ok(file) = File::open(self.place()) else {
            return BTreeSet::new();
        };
        let mut text = String::new();
        if file.take(LONGEST_BYTES).read_to_string(&mut text).is_err() {
            return BTreeSet::new();
        }
        let copies = text.split_terminator(SEPARATOR).filter_map(|copy| {
            let (content, name) = copy.split_once(' ')?;
            Some((RepositoryPath::parse(name)?, content.to_owned()))
        });
        copies.collect()
    }

    pub fn add(self, files: &SavedFiles) {
        let mut copies = self.copies();
        copies.extend(files.fingerprints());
        self.write(&copies);
    }

    /// I file a cui manca qualcosa rispetto alla copia. Da dire una volta sola, a operazione finita.
    pub async fn take(self) -> Vec<String> {
        self.take_except(&BTreeSet::new()).await
    }

    /// Come [`Self::take`], tranne quelli che c'erano già prima: ne parlerà l'operazione che li aspetta.
    pub async fn take_except(self, before: &BTreeSet<Copy>) -> Vec<String> {
        self.forget_those_back().await;
        let (waiting, mine) = self
            .copies()
            .into_iter()
            .partition(|copy| before.contains(copy));
        self.write(&waiting);
        let names: BTreeSet<_> = mine.into_iter().map(|(path, _)| path.to_string()).collect();
        names.into_iter().collect()
    }

    /// Dimentica i file che sono di nuovo identici alla copia: all'utente non manca nulla. Da chiamare anche quando
    /// un'operazione non è riuscita, o ne parlerebbe un'altra.
    pub async fn forget_those_back(self) {
        let mut copies = self.copies();
        let files = copies.iter().map(|(path, _)| path.clone());
        let files: BTreeSet<_> = files.collect();
        // Quasi sempre.
        let Ok(files) = ChosenFiles::try_from(files.into_iter().collect::<Vec<_>>()) else {
            return;
        };
        match SavedFiles::read(self.git, self.layout, &files, Purpose::Recognise).await {
            Ok(now) => {
                let now = now.fingerprints();
                copies.retain(|(path, content)| now.get(path) != Some(content));
                self.write(&copies);
            }
            // Al più si parla di una copia che non serviva.
            Err(error) => tracing::warn!(%error, "the copies in the trash were not compared"),
        }
    }

    fn write(self, copies: &BTreeSet<Copy>) {
        if let Err(error) = self.try_to_write(copies) {
            tracing::warn!(%error, "the list of the files in the trash was not updated");
        }
    }

    fn try_to_write(self, copies: &BTreeSet<Copy>) -> io::Result<()> {
        // Quasi sempre non c'è, e non deve esserci.
        if *copies == self.copies() {
            return Ok(());
        }
        #[cfg(test)]
        talea_git::faults::before_writing()?;
        if copies.is_empty() {
            return std::fs::remove_file(self.place());
        }
        let mut file = NamedTempFile::new_in(self.layout.git_dir())?;
        for (path, content) in copies {
            write!(file, "{content} {path}{SEPARATOR}")?;
        }
        // Sostituisce il file, senza scriverci dentro: potrebbe essere un collegamento.
        file.persist(self.place())?;
        Ok(())
    }

    fn place(self) -> PathBuf {
        self.layout.git_dir().join(NAME)
    }
}
