//! Un repository di questo PC da cui ricevere, o a cui inviare: la cartella può essere ammessa, e portare altrove.

use std::path::{Component, Path, PathBuf};

use talea_core::OperationError;

use super::{FolderAccess, path_not_found};

/// Dove git cerca il repository, dato il percorso scritto nell'indirizzo: vedi `enter_repo` in `path.c`.
const ENDINGS: [&str; 4] = ["", "/.git", ".git", ".git/.git"];

/// Un repository vero ne ha molti di meno.
const MOST_PLACES: usize = 100;

impl FolderAccess {
    /// Controlla tutti i posti in cui git leggerebbe o scriverebbe, seguendo i rimandi da uno all'altro. Va fuori dai
    /// thread asincroni.
    pub(super) fn check_neighbour(&self, folder: &Path) -> Result<(), OperationError> {
        let ending = |ending: &&str| {
            let mut place = folder.as_os_str().to_owned();
            place.push(ending);
            PathBuf::from(place)
        };
        let mut waiting: Vec<_> = ENDINGS.iter().map(ending).collect();
        let mut seen = Vec::new();
        while let Some(place) = waiting.pop() {
            // Prima di toccare il disco: un percorso di rete come `\\server\x` farebbe già partire una connessione.
            self.require(&without_steps_up(&place))?;
            let Ok(real) = dunce::canonicalize(&place) else {
                continue;
            };
            self.require(&real)?;
            if seen.contains(&real) {
                continue;
            }
            if seen.len() == MOST_PLACES {
                return Err(Self::outside(&place));
            }
            waiting.extend(places_named_in(&real));
            seen.push(real);
        }
        if seen.is_empty() {
            return Err(path_not_found(folder, "there is nothing there"));
        }
        Ok(())
    }
}

/// Altri posti a cui rimanda una cartella git, o un file che ne fa le veci.
fn places_named_in(place: &Path) -> Vec<PathBuf> {
    let read = |file: &Path| std::fs::read(file).ok();
    let text = |content: Vec<u8>| String::from_utf8_lossy(&content).into_owned();
    if place.is_file() {
        // `gitdir: ../app/.git`. Un altro file, come un archivio di git, non rimanda a niente.
        let content = read(place).map(text).unwrap_or_default();
        let target = content.strip_prefix("gitdir:").map(str::trim);
        let folder = place.parent();
        return target
            .zip(folder)
            .map(|(target, folder)| folder.join(target))
            .into_iter()
            .collect();
    }
    let objects = place.join("objects");
    let mut places = vec![place.join("refs")];
    if let Some(common) = read(&place.join("commondir")).map(text) {
        places.push(place.join(common.trim()));
    }
    if let Some(others) = read(&objects.join("info/alternates")).map(text) {
        let others = others.lines().filter(|line| !line.starts_with('#'));
        places.extend(others.map(|other| objects.join(other.trim())));
    }
    places.push(objects);
    places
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
