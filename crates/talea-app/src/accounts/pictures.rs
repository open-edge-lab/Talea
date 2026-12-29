//! Le immagini delle persone: si scaricano una volta, e poi stanno su disco.

use std::cmp::Reverse;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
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

/// Quanto occupano tutte insieme: basta per migliaia di persone. Un server potrebbe dare un indirizzo nuovo a ogni
/// domanda.
const MOST_BYTES: u64 = 64 * 1024 * 1024;

/// Dove stanno le immagini già scaricate.
#[derive(Debug, Clone)]
pub struct PictureShelf {
    /// Senza, si scaricano ogni volta.
    folder: Option<PathBuf>,
    /// Quanto spazio occupano. Manca finché non si è guardato che cosa è rimasto dalle altre volte.
    used: Arc<Mutex<Option<u64>>>,
    downloads: Arc<Semaphore>,
}

impl PictureShelf {
    pub fn new(folder: Option<PathBuf>) -> Self {
        Self {
            folder,
            used: Arc::default(),
            downloads: Arc::new(Semaphore::new(AT_ONCE)),
        }
    }

    /// Un disco che non va non impedisce di vedere un'immagine: al più si scarica di nuovo.
    async fn find(&self, id: &PictureId) -> Option<Picture> {
        let folder = self.folder.clone()?;
        let (place, used) = (folder.join(id.as_str()), Arc::clone(&self.used));
        let reading = tokio::task::spawn_blocking(move || {
            lock(&used).get_or_insert_with(|| tidy(&folder, MOST_BYTES));
            std::fs::read(place).ok().and_then(Picture::of)
        });
        reading.await.ok().flatten()
    }

    async fn keep(&self, id: &PictureId, picture: &Picture) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        let (place, content) = (folder.join(id.as_str()), picture.content.clone());
        let used = Arc::clone(&self.used);
        let writing = tokio::task::spawn_blocking(move || {
            write(&folder, &place, &content)?;
            let mut used = lock(&used);
            let size = u64::try_from(content.len()).unwrap_or(u64::MAX);
            let now = used.unwrap_or(0).saturating_add(size);
            // Lasciandone la metà non si ricomincia subito.
            *used = Some(if now > MOST_BYTES {
                tidy(&folder, MOST_BYTES / 2)
            } else {
                now
            });
            Ok::<_, io::Error>(())
        });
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

/// Toglie quelle vecchie, e le meno recenti di quelle che non ci stanno. Restituisce quanto occupano le altre.
fn tidy(folder: &Path, most: u64) -> u64 {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let known = entries.filter_map(|entry| {
        let found = entry.metadata().ok()?;
        Some((found.modified().ok()?, found.len(), entry.path()))
    });
    let mut known: Vec<_> = known.collect();
    known.sort_by_key(|(written, ..)| Reverse(*written));
    let mut used = 0;
    for (written, size, place) in known {
        let is_old = written.elapsed().is_ok_and(|age| age > LASTING);
        if !is_old && used + size <= most {
            used += size;
        } else if let Err(error) = std::fs::remove_file(place) {
            tracing::debug!(%error, "an old picture is still there");
        }
    }
    used
}

fn lock(used: &Mutex<Option<u64>>) -> MutexGuard<'_, Option<u64>> {
    // Dentro c'è solo un numero, sempre valido.
    used.lock().unwrap_or_else(PoisonError::into_inner)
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

    use super::{LASTING, PictureShelf, tidy};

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

    #[test]
    fn only_the_newest_pictures_stay() {
        let folder = tempfile::tempdir().unwrap();
        let hours = |count| Duration::from_hours(count);
        for (name, age) in [
            ("newest", hours(1)),
            ("new", hours(2)),
            ("later", hours(3)),
            ("old", LASTING + hours(1)),
        ] {
            let place = folder.path().join(name);
            std::fs::write(&place, [0; 100]).unwrap();
            let file = File::options().write(true).open(place).unwrap();
            file.set_modified(SystemTime::now() - age).unwrap();
        }
        let left = || {
            let entries = std::fs::read_dir(folder.path()).unwrap();
            let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
            let mut names: Vec<_> = names.collect();
            names.sort();
            names.join(" ")
        };
        assert_eq!(
            (tidy(folder.path(), 1000), left()),
            (300, "later new newest".to_owned())
        );
        assert_eq!(
            (tidy(folder.path(), 250), left()),
            (200, "new newest".to_owned())
        );
        assert_eq!(tidy(&folder.path().join("missing"), 1000), 0);
    }
}
