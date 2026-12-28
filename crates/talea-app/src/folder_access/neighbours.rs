//! Un repository di questo PC da cui ricevere, o a cui inviare: la cartella può essere ammessa, e portare altrove.

use std::io::{self, Read};
use std::mem::{self, Discriminant};
use std::path::{Component, Path, PathBuf};

use talea_core::{ErrorCode, OperationError};

use super::{FolderAccess, path_not_found};

/// Dove git cerca il repository, dato il percorso scritto nell'indirizzo: vedi `enter_repo` in `path.c`. Il terzo solo
/// su Windows, se il percorso finisce con una barra rovesciata.
const ENDINGS: [&str; 5] = ["", "/.git", "/.git/.git", ".git", ".git/.git"];

/// Un repository vero ne ha molti di meno.
const MOST_PLACES: usize = 100;

/// Fra riferimenti e contenuti che git non ha ancora riunito. Di solito sono qualche migliaio.
const MOST_ENTRIES: usize = 200_000;

/// In questi file git scrive qualche riga.
const LONGEST_FILE: u64 = 64 * 1024;

/// Dove ci sono i commit, e i nomi che portano ai commit.
const CONTENTS: [&str; 3] = ["objects", "refs", "reftable"];

/// Un posto a cui si arriva da un altro. Lo stesso può esserlo in più modi, e in ognuno git ci guarda cose diverse.
enum Place {
    /// Una cartella git, o un file che ne fa le veci. Senza `HEAD` git non la riconosce, e non si ferma lì.
    Repository(PathBuf),
    /// La cartella a cui rimanda quella di un worktree.
    Common(PathBuf),
    /// Una cartella di contenuti o di riferimenti.
    Contents(PathBuf),
}

/// Segue i rimandi da un posto all'altro.
struct Visit<'a> {
    access: &'a FolderAccess,
    waiting: Vec<Place>,
    /// Posti già visti, e come che cosa.
    seen: Vec<(Discriminant<Place>, PathBuf)>,
    entries: usize,
}

impl FolderAccess {
    /// Controlla tutti i posti in cui git leggerebbe o scriverebbe, seguendo i rimandi da uno all'altro. Va fuori dai
    /// thread asincroni.
    pub(super) fn check_neighbour(&self, folder: &Path) -> Result<(), OperationError> {
        let mut visit = Visit {
            access: self,
            waiting: Vec::new(),
            seen: Vec::new(),
            entries: 0,
        };
        let places = ENDINGS.map(|ending| {
            let mut place = folder.as_os_str().to_owned();
            place.push(ending);
            PathBuf::from(place)
        });
        // Prima di toccare il disco: un percorso di rete come `\\server\x` farebbe già partire una connessione. Gli
        // altri sono accanto a questo, o dentro.
        if !places
            .iter()
            .any(|place| self.allows(&without_steps_up(place)))
        {
            return Err(Self::outside(folder));
        }
        for place in places {
            visit.enter(&Place::Repository(place))?;
        }
        while let Some(place) = visit.waiting.pop() {
            self.require(&without_steps_up(place.path()))?;
            visit.enter(&place)?;
        }
        if visit.seen.is_empty() {
            return Err(path_not_found(folder, "there is nothing there"));
        }
        Ok(())
    }
}

impl Place {
    fn path(&self) -> &Path {
        match self {
            Self::Repository(path) | Self::Common(path) | Self::Contents(path) => path,
        }
    }
}

impl Visit<'_> {
    /// Un posto che non c'è non porta da nessuna parte.
    fn enter(&mut self, place: &Place) -> Result<(), OperationError> {
        let Ok(real) = dunce::canonicalize(place.path()) else {
            return Ok(());
        };
        self.access.require(&real)?;
        let seen = (mem::discriminant(place), real.clone());
        if self.seen.contains(&seen) {
            return Ok(());
        }
        if self.seen.len() == MOST_PLACES {
            return Err(FolderAccess::outside(&real));
        }
        self.seen.push(seen);
        // Git fa partire i percorsi relativi da come ci è arrivato, e non da dove si trova davvero.
        let reached = place.path();
        let found = match place {
            _ if real.is_file() => self.look_into_file(reached),
            Place::Repository(_) if real.join("HEAD").symlink_metadata().is_err() => Ok(()),
            Place::Repository(_) | Place::Common(_) => self.look_into_repository(reached),
            Place::Contents(_) => self.look_into_contents(&real),
        };
        // Se non si riesce a leggerlo non si sa dove porta.
        found.map_err(|error| {
            let detail = format!("{}: {error}", real.display());
            OperationError::new(ErrorCode::RepositoryOutsideAllowedRoots, detail)
        })
    }

    fn look_into_repository(&mut self, folder: &Path) -> io::Result<()> {
        if let Some(common) = read_short(&folder.join("commondir"))? {
            let common = common.trim_end_matches(['\n', '\r']);
            self.waiting.push(Place::Common(folder.join(common)));
        }
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            // Gli hook possono stare dove vogliono: git non risponde con ciò che contengono.
            if entry.file_type()?.is_symlink() && entry.file_name() != "hooks" {
                self.waiting.push(Place::Contents(entry.path()));
            }
        }
        let contents = CONTENTS.map(|name| Place::Contents(folder.join(name)));
        self.waiting.extend(contents);
        Ok(())
    }

    /// Lì dentro ogni collegamento può portare altrove, e git lo segue.
    fn look_into_contents(&mut self, folder: &Path) -> io::Result<()> {
        // Altri contenuti, di un repository da cui questo prende in prestito.
        if let Some(others) = read_short(&folder.join("info/alternates"))? {
            for other in others.split('\n').filter(|line| !line.starts_with('#')) {
                if other.starts_with('"') {
                    return Err(io::Error::other("a quoted path is not understood"));
                }
                self.waiting.push(Place::Contents(folder.join(other)));
            }
        }
        let mut folders = vec![folder.to_owned()];
        while let Some(folder) = folders.pop() {
            let entries = match std::fs::read_dir(folder) {
                Ok(entries) => entries,
                // Un altro git può averla appena tolta.
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            for entry in entries {
                let entry = entry?;
                self.entries += 1;
                if self.entries > MOST_ENTRIES {
                    return Err(io::Error::other("there are too many files"));
                }
                let kind = entry.file_type()?;
                if kind.is_symlink() {
                    self.waiting.push(Place::Contents(entry.path()));
                } else if kind.is_dir() {
                    folders.push(entry.path());
                }
            }
        }
        Ok(())
    }

    /// `gitdir: ../app/.git`. Un altro file, come un archivio di git, non rimanda a niente.
    fn look_into_file(&mut self, file: &Path) -> io::Result<()> {
        const START: &str = "gitdir: ";
        let mut start = [0; START.len()];
        let is_short = std::fs::File::open(file)?.read_exact(&mut start).is_err();
        if is_short || start != *START.as_bytes() {
            return Ok(());
        }
        let content = read_short(file)?.unwrap_or_default();
        let target = content.strip_prefix(START).unwrap_or_default();
        let target = target.trim_end_matches(['\n', '\r']);
        if let Some(folder) = file.parent() {
            self.waiting.push(Place::Repository(folder.join(target)));
        }
        Ok(())
    }
}

/// Il contenuto di uno di quei piccoli file, se c'è. Un altro può essere enorme, o non finire mai.
fn read_short(file: &Path) -> io::Result<Option<String>> {
    match file.metadata() {
        Ok(found) if found.is_file() && found.len() <= LONGEST_FILE => {}
        Ok(_) => return Err(io::Error::other("it is not one of the files of git")),
        Err(_) => return Ok(None),
    }
    let mut content = String::new();
    let mut opened = std::fs::File::open(file)?.take(LONGEST_FILE);
    opened.read_to_string(&mut content)?;
    if content.contains('\0') {
        // Per git il testo finirebbe lì.
        return Err(io::Error::other("it is not a text"));
    }
    Ok(Some(content))
}

/// Il percorso senza `..`, come lo si legge.
fn without_steps_up(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for component in path.components() {
        if component == Component::ParentDir {
            plain.pop();
        } else {
            plain.push(component);
        }
    }
    plain
}
