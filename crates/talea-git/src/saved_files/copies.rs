//! Copie esatte che non tornano al loro posto: vanno accanto, o nel cestino.

use std::collections::BTreeMap;
use std::path::PathBuf;

use talea_core::{RepositoryLayout, RepositoryPath};

use super::batch::BatchWriter;
use super::{Content, SavedFiles, make_folder_for, write_objects};
use crate::error::GitError;
use crate::runner::Git;

impl SavedFiles {
    /// Vero se non c'è nulla da copiare: un file che mancava e un collegamento non hanno un contenuto.
    pub fn is_empty(&self) -> bool {
        self.contents().next().is_none()
    }

    /// Con che cosa si riconosce il contenuto di ognuno, byte per byte.
    pub fn fingerprints(&self) -> BTreeMap<RepositoryPath, String> {
        let known = self.0.iter().filter_map(|(path, content)| match content {
            Content::File { object, .. } => Some((path.clone(), object.to_string())),
            _ => None,
        });
        known.collect()
    }

    /// Dimentica com'erano alcuni file.
    pub fn forget(&mut self, files: &[RepositoryPath]) {
        self.0.retain(|path, _| !files.contains(path));
    }

    /// Scrive ogni file nel posto che gli assegna `place`, e dice quali ha usato. Dev'essere libero: chi c'è già non si
    /// tocca. Su Unix li legge solo l'utente: non si sa più chi potesse leggere gli originali.
    pub async fn copy_to(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        mut place: impl FnMut(&RepositoryPath) -> PathBuf,
    ) -> Result<Vec<PathBuf>, GitError> {
        let mut writer = BatchWriter::private();
        let mut places = Vec::new();
        for (path, content) in self.contents() {
            let Content::File {
                object,
                is_executable,
            } = content
            else {
                continue;
            };
            let place = place(path);
            make_folder_for(&place)?;
            writer.expect(*object, place.clone(), *is_executable, None);
            places.push(place);
        }
        if !writer.is_empty() {
            write_objects(git, repository, writer).await?;
        }
        Ok(places)
    }

    fn contents(&self) -> impl Iterator<Item = (&RepositoryPath, &Content)> {
        let files = self.0.iter();
        files.filter(|(_, content)| matches!(content, Content::File { .. }))
    }
}
