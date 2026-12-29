//! Le immagini delle persone: si scaricano una volta, e poi stanno su disco.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use talea_core::{CommitId, CommitPicture, ErrorCode, OperationError, Picture, PictureId};
use talea_hosting::{MOST_AUTHORS, ReadAuthors, download_picture};
use tempfile::NamedTempFile;
use tokio::sync::Semaphore;

use super::Accounts;
use crate::requests::HostedProject;

/// Quante se ne scaricano insieme.
const AT_ONCE: usize = 6;

/// Chi cambia immagine ne ha una con un altro indirizzo: quella vecchia non la chiede più nessuno.
const LASTING: Duration = Duration::from_hours(30 * 24);

/// Dove stanno le immagini già scaricate.
#[derive(Debug, Clone)]
pub struct PictureShelf {
    /// Senza, si scaricano ogni volta.
    folder: Option<PathBuf>,
    is_tidy: Arc<OnceLock<()>>,
    downloads: Arc<Semaphore>,
}

impl PictureShelf {
    pub fn new(folder: Option<PathBuf>) -> Self {
        Self {
            folder,
            is_tidy: Arc::default(),
            downloads: Arc::new(Semaphore::new(AT_ONCE)),
        }
    }

    /// Un disco che non va non impedisce di vedere un'immagine: al più si scarica di nuovo.
    async fn find(&self, id: &PictureId) -> Option<Picture> {
        let folder = self.folder.clone()?;
        let (place, is_tidy) = (folder.join(id.as_str()), Arc::clone(&self.is_tidy));
        let reading = tokio::task::spawn_blocking(move || {
            is_tidy.get_or_init(|| forget_old(&folder));
            std::fs::read(place).ok().and_then(Picture::of)
        });
        reading.await.ok().flatten()
    }

    async fn keep(&self, id: &PictureId, picture: &Picture) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        let (place, content) = (folder.join(id.as_str()), picture.content.clone());
        let writing = tokio::task::spawn_blocking(move || write(&folder, &place, &content));
        if let Ok(Err(error)) = writing.await {
            tracing::warn!(%error, "a picture was not kept");
        }
    }
}

/// Un'altra Talea può leggerla o scriverla nello stesso momento: compare tutta insieme.
fn write(folder: &Path, place: &Path, content: &[u8]) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let mut temporary = NamedTempFile::new_in(folder)?;
    temporary.write_all(content)?;
    temporary.persist(place)?;
    Ok(())
}

fn forget_old(folder: &Path) {
    let is_old = |entry: &std::fs::DirEntry| {
        let written = entry.metadata().and_then(|metadata| metadata.modified());
        written.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > LASTING))
    };
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    for entry in entries.filter(is_old) {
        if let Err(error) = std::fs::remove_file(entry.path()) {
            tracing::debug!(%error, "an old picture is still there");
        }
    }
}

impl Accounts {
    /// Un'immagine che un servizio ha nominato, o già scaricata un'altra volta.
    pub async fn picture(&self, id: &PictureId) -> Result<Picture, OperationError> {
        if let Some(picture) = self.shelf.find(id).await {
            return Ok(picture);
        }
        let address = self.pictures.address_of(id).ok_or_else(|| {
            let detail = "no service has named this picture";
            OperationError::new(ErrorCode::ProjectNotFound, detail)
        })?;
        let _turn = self.shelf.downloads.acquire().await;
        // Mentre si aspettava può averla scaricata qualcun altro.
        if let Some(picture) = self.shelf.find(id).await {
            return Ok(picture);
        }
        let picture = download_picture(&self.http()?, address).await?;
        self.shelf.keep(id, &picture).await;
        Ok(picture)
    }

    /// Le immagini di chi ha scritto dei commit, per ciò che ne sa il servizio di un progetto.
    pub async fn authors(
        self: &Arc<Self>,
        hosted: &HostedProject,
        commits: &[CommitId],
    ) -> Result<Vec<CommitPicture>, OperationError> {
        let mut found = Vec::new();
        for commits in commits.chunks(MOST_AUTHORS) {
            let reading = ReadAuthors {
                project: hosted.place.project.clone(),
                commits: commits.to_vec(),
            };
            found.extend(self.call(&hosted.place.server, &reading).await?);
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;
    use std::time::{Duration, SystemTime};

    use talea_core::{Picture, PictureId, PictureKind};

    use super::{LASTING, PictureShelf};

    /// Un'immagine di 64 punti per 64, o almeno il suo inizio.
    const CONTENT: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x40\0\0\0\x40and so on";

    fn id(byte: u8) -> PictureId {
        PictureId::of(&[byte; 16])
    }

    #[tokio::test]
    async fn a_picture_stays_when_talea_is_closed() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("pictures");
        let shelf = PictureShelf::new(Some(place.clone()));
        assert_eq!(shelf.find(&id(1)).await, None);
        let picture = Picture::of(CONTENT.to_vec()).unwrap();
        shelf.keep(&id(1), &picture).await;

        let later = PictureShelf::new(Some(place.clone()));
        assert_eq!(later.find(&id(1)).await, Some(picture));
        // Un file rovinato è come se non ci fosse: si scarica di nuovo.
        std::fs::write(place.join(id(1).as_str()), "<html>").unwrap();
        assert_eq!(later.find(&id(1)).await, None);
    }

    #[tokio::test]
    async fn old_pictures_do_not_pile_up() {
        let folder = tempfile::tempdir().unwrap();
        for (byte, age) in [(1, LASTING + Duration::from_hours(1)), (2, LASTING / 2)] {
            let mut file = File::create(folder.path().join(id(byte).as_str())).unwrap();
            file.write_all(CONTENT).unwrap();
            file.set_modified(SystemTime::now() - age).unwrap();
        }
        let shelf = PictureShelf::new(Some(folder.path().to_owned()));
        let found = shelf.find(&id(2)).await.map(|picture| picture.kind);
        assert_eq!(found, Some(PictureKind::Png));
        assert_eq!(shelf.find(&id(1)).await, None);
        assert_eq!(folder.path().read_dir().unwrap().count(), 1);
    }

    /// Senza cartella si scaricano ogni volta, e non si scrive nulla.
    #[tokio::test]
    async fn pictures_can_stay_off_the_disk() {
        let shelf = PictureShelf::new(None);
        let picture = Picture::of(CONTENT.to_vec()).unwrap();
        shelf.keep(&id(1), &picture).await;
        assert_eq!(shelf.find(&id(1)).await, None);
    }
}
