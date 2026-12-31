//! Unione di due versioni di un file, senza passare dalla cartella né dallo stage.

use std::time::Duration;

use talea_core::{ConflictSide, RepositoryLayout};

use crate::error::GitError;
use crate::hashing::store_content;
use crate::merging_by_line::OF_CONFLICT;
use crate::object_id::ObjectId;
use crate::registered::Registered;
use crate::runner::Git;
use crate::version::GitVersion;

/// Le versioni da unire, e quella da cui vengono tutte e due.
#[derive(Debug, Clone, Copy)]
pub struct Versions<'a> {
    pub base: &'a Registered,
    pub ours: &'a Registered,
    pub theirs: &'a Registered,
}

/// Niente se hanno cambiato le stesse righe, o se non sono file di testo.
pub async fn merge_versions(
    git: &Git,
    repository: &RepositoryLayout,
    versions: Versions<'_>,
) -> Result<Option<Registered>, GitError> {
    let Versions { base, ours, theirs } = versions;
    if ![base, ours, theirs].into_iter().all(is_file) {
        return Ok(None);
    }
    let objects = [ours, base, theirs].map(|version| Some(version.object));
    let answer = merge_file(git, repository, objects, None, Lines::OfMerge).await?;
    // Risponde con quanti sono i conflitti, o con un errore se non è testo.
    let Some(merged) = answer.filter(|answer| answer.is_whole) else {
        return Ok(None);
    };
    let is_mode_theirs = theirs.mode != base.mode;
    let mode = if is_mode_theirs { theirs } else { ours }.mode.clone();
    let object = store_content(git, repository, merged.content).await?;
    Ok(Some(Registered { mode, object }))
}

/// Tiene una delle due versioni solo dove si scontrano: altrove restano le modifiche di tutte e due. Niente se il file
/// non si può unire riga per riga, e allora si può scegliere solo per intero.
pub async fn merge_favoring(
    git: &Git,
    repository: &RepositoryLayout,
    [ours, base, theirs]: [Option<&Registered>; 3],
    side: ConflictSide,
) -> Result<Option<Registered>, GitError> {
    let (Some(ours), Some(theirs)) = (ours, theirs) else {
        return Ok(None);
    };
    let known = [Some(ours), base, Some(theirs)];
    if !known.iter().flatten().all(|version| is_file(version)) {
        return Ok(None);
    }
    let objects = known.map(|version| version.map(|version| version.object));
    let merged = merge_file(git, repository, objects, Some(side), Lines::OfMerge);
    let Some(merged) = merged.await? else {
        return Ok(None);
    };
    let base = base.map(|base| base.mode.as_str());
    let mode = match side {
        ConflictSide::Ours if base == Some(ours.mode.as_str()) => theirs,
        ConflictSide::Theirs if base == Some(theirs.mode.as_str()) => ours,
        ConflictSide::Ours => ours,
        ConflictSide::Theirs => theirs,
    };
    let mode = mode.mode.clone();
    let object = store_content(git, repository, merged.content).await?;
    Ok(Some(Registered { mode, object }))
}

/// Collegamenti e submodule non hanno righe.
pub fn is_file(version: &Registered) -> bool {
    version.mode.starts_with("100")
}

/// Due versioni di un file insieme.
pub struct MergedFile {
    /// Dove si scontrano contiene i segni che le separano.
    pub content: Vec<u8>,
    /// Vero se non si scontrano da nessuna parte.
    pub is_whole: bool,
}

/// Come si trovano le righe in comune: può cambiare dove due versioni si scontrano.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lines {
    /// Come quando git unisce due commit.
    OfMerge,
    /// Come quando riapre un conflitto.
    OfReopening,
}

/// Il modo che usa git unendo due commit, `histogram`, può metterci minuti se in un file lunghissimo cambia una riga sì
/// e una no. Dopo questo tempo si passa a quello di sempre: divide il file un po' peggio, ma finisce.
pub const QUICK_ENOUGH: Duration =
    Duration::from_secs(if cfg!(feature = "faults") { 20 } else { 5 });

/// Prima versione a cui, unendo un file, si può dire come cercarle.
const FIRST_WITH_ALGORITHM: GitVersion = GitVersion::new(2, 44, 0);

impl Lines {
    /// Tutti i modi che questa versione di git sa ripetere.
    pub fn every(git: &Git) -> &'static [Self] {
        if git.version() >= FIRST_WITH_ALGORITHM {
            &[Self::OfMerge, Self::OfReopening]
        } else {
            &[Self::OfReopening]
        }
    }
}

/// La versione corrente, quella da cui vengono tutte e due, e quella in arrivo. Senza quella di partenza sono state
/// aggiunte tutte e due. Con `favored`, dove si scontrano resta una sola parte. Niente se non sono file di testo.
pub async fn merge_file(
    git: &Git,
    repository: &RepositoryLayout,
    versions: [Option<ObjectId>; 3],
    favored: Option<ConflictSide>,
    lines: Lines,
) -> Result<Option<MergedFile>, GitError> {
    let contents = read_versions(git, repository, versions).await?;
    let contents = contents.each_ref().map(Vec::as_slice);
    merge_contents(git, repository, contents, favored, lines).await
}

/// I contenuti di più versioni di un file. Quella che manca è vuota.
pub async fn read_versions(
    git: &Git,
    repository: &RepositoryLayout,
    [ours, base, theirs]: [Option<ObjectId>; 3],
) -> Result<[Vec<u8>; 3], GitError> {
    let read = async |object: Option<ObjectId>| match object {
        Some(object) => {
            let arguments = ["blob".to_owned(), object.to_string()];
            let reading = git.reading(repository, "cat-file", arguments);
            reading.of_real_objects().output().await
        }
        None => Ok(Vec::new()),
    };
    let contents = tokio::try_join!(read(ours), read(base), read(theirs))?;
    Ok(contents.into())
}

/// Come [`merge_file`], se i contenuti sono già stati letti.
pub async fn merge_contents(
    git: &Git,
    repository: &RepositoryLayout,
    contents: [&[u8]; 3],
    favored: Option<ConflictSide>,
    lines: Lines,
) -> Result<Option<MergedFile>, GitError> {
    /// Oltre questo numero non sono conflitti.
    const MOST_CONFLICTS: i32 = 127;
    let folder =
        tempfile::tempdir().map_err(|error| GitError::file(&std::env::temp_dir(), error))?;
    let places = ["ours", "base", "theirs"].map(|name| folder.path().join(name));
    for (place, content) in places.iter().zip(contents) {
        std::fs::write(place, content).map_err(|error| GitError::file(place, error))?;
    }
    let favored = favored.map(|side| match side {
        ConflictSide::Ours => "--ours",
        ConflictSide::Theirs => "--theirs",
    });
    let is_known = Lines::every(git).contains(&lines) && lines == Lines::OfMerge;
    let merge = async |algorithm: Option<&'static str>, limit: Option<Duration>| {
        let options = ["--stdout", "--quiet"].into_iter();
        let options = options.chain(favored).chain(algorithm);
        let names = OF_CONFLICT.iter().flat_map(|name| ["-L", *name]);
        let places = places.iter().map(|place| place.clone().into_os_string());
        let arguments = options.chain(names).map(Into::into).chain(places);
        let reading = git.reading(repository, "merge-file", arguments);
        let reading = match limit {
            Some(limit) => reading.within(limit),
            None => reading,
        };
        reading.answer().await
    };
    let answer = if is_known {
        match merge(Some("--diff-algorithm=histogram"), Some(QUICK_ENOUGH)).await {
            Err(GitError::TimedOut { .. }) => merge(None, None).await,
            answer => answer,
        }
    } else {
        merge(None, None).await
    };
    let (code, content) = answer?;
    Ok(match code {
        Some(count @ 0..=MOST_CONFLICTS) => Some(MergedFile {
            content,
            is_whole: count == 0,
        }),
        _ => None,
    })
}
