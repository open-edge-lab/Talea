//! Un file in conflitto, diviso dove le due versioni si scontrano.
//!
//! Le versioni vengono dallo stage: i segni che si trovano nel file possono far parte del testo, e l'utente può averli
//! già toccati.

mod changes;
mod encoding;
mod joining;
mod versions;
mod written;

use std::ops::Range;

use talea_core::{
    ConflictContent, ConflictPart, ConflictSide, LineEnding, RepositoryLayout, RepositoryPath,
    TextEncoding, WholeReason,
};

use self::changes::{Counted, read_changes};
use self::encoding::decode;
pub(crate) use self::encoding::encode;
use self::joining::{Changes, Piece, Texts, join};
pub(crate) use self::versions::Versions;
use self::versions::{Content, kind_of, lines_of, source_of};
pub(crate) use self::written::Written;
use crate::chosen_versions::ChosenVersions;
use crate::conflict_state::ConflictState;
use crate::error::GitError;
use crate::hand_written::is_as_shown;
use crate::hashing::{Purpose, hash_as_registered};
use crate::runner::Git;
use crate::staged_file::{SETTLED, StagedFile};
use crate::work_file::WorkFile;

/// Con più pezzi di così nessuno sceglierebbe uno per uno, e la pagina che li mostra tutti si bloccherebbe.
const MOST_PIECES: usize = 4_000;

/// Contenuto di un file in conflitto, anche se è già stato risolto.
pub async fn read_conflict_content(
    git: &Git,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<ConflictContent, GitError> {
    let state = ConflictState::read(git, repository, path).await?;
    let conflict = state.versions(git, repository).await?;
    let versions = match Versions::read(git, repository, &conflict).await? {
        Ok(versions) => versions,
        Err(reason) => return whole(git, repository, &state, &conflict, reason).await,
    };
    let written = Written::read(repository, path)?;
    let (pieces, is_shown) = tokio::try_join!(
        split(git, repository, &versions),
        written.shows_both(git, repository, &versions),
    )?;
    if pieces.len() > MOST_PIECES {
        return whole(git, repository, &state, &conflict, WholeReason::TooLarge).await;
    }
    let file = Described::of(&versions);
    let sides = [ConflictSide::Ours, ConflictSide::Theirs];
    let chosen = || {
        sides
            .iter()
            .any(|side| written.is_like(&file.favoring(&pieces, *side)))
    };
    let is_written_by_hand = !is_shown && !written.is_one_of(&versions) && !chosen();
    Ok(ConflictContent::Text {
        is_written_by_hand: is_written_by_hand || is_staged_by_hand(repository, &state, &conflict),
        encoding: versions.encoding,
        line_ending: usual_ending(&file.ours)
            .or_else(|| usual_ending(&file.theirs))
            .unwrap_or(LineEnding::Lf),
        version: written.version_with(&state, &conflict),
        source: source_of(&conflict),
        parts: pieces.iter().map(|piece| file.describe(piece)).collect(),
    })
}

/// Vero se in stage c'è un testo che non è nessuna delle versioni, e che non viene da una scelta. Nella cartella può
/// esserci altro, ma salvando sparirebbe anche quello.
fn is_staged_by_hand(
    repository: &RepositoryLayout,
    state: &ConflictState,
    conflict: &StagedFile,
) -> bool {
    let Some(settled) = state.staged().version(SETTLED) else {
        return false;
    };
    let versions = conflict.entries().iter().map(|entry| entry.object);
    let choices = ChosenVersions::read(repository);
    !versions
        .chain(choices.chosen())
        .any(|object| object == settled.object)
}

/// Un file di cui si può scegliere solo una versione intera.
async fn whole(
    git: &Git,
    repository: &RepositoryLayout,
    state: &ConflictState,
    conflict: &StagedFile,
    reason: WholeReason,
) -> Result<ConflictContent, GitError> {
    let path = conflict.path();
    // Senza i suoi filtri un file di Git LFS non si riconosce: meglio non dire nulla che dare un allarme falso.
    let is_comparable = reason != WholeReason::Pointer
        && matches!(
            WorkFile::find(repository.root(), path),
            WorkFile::File { .. }
        );
    let is_written_by_hand = is_comparable && {
        let names = [path.to_string()];
        let written = hash_as_registered(git, repository, &names, Purpose::Recognise).await?;
        let versions = conflict.entries().iter().map(|entry| entry.object);
        // Scegliendone una resta ciò che l'altra ha cambiato altrove: non è nessuna delle due.
        let known = ChosenVersions::read(repository);
        !versions
            .chain(known.chosen())
            .any(|object| written.contains(&object))
            && !is_as_shown(git, repository, path).await?
    };
    Ok(ConflictContent::Whole {
        reason,
        conflict: kind_of(conflict),
        is_written_by_hand: is_written_by_hand || is_staged_by_hand(repository, state, conflict),
    })
}

async fn split(
    git: &Git,
    repository: &RepositoryLayout,
    versions: &Versions,
) -> Result<Vec<Piece>, GitError> {
    let file = Described::of(versions);
    let count = |content: &Content, lines: &[&[u8]]| Counted {
        object: content.object,
        lines: lines.len(),
    };
    let ours = count(&versions.ours, &file.ours);
    let theirs = count(&versions.theirs, &file.theirs);
    let base = versions.base.as_ref().map(|base| count(base, &file.base));
    let since_base = async |version: Counted| match base {
        Some(base) => read_changes(git, repository, base, version).await,
        None => Ok(Vec::new()),
    };
    let (from_ours, from_theirs, between) = tokio::try_join!(
        since_base(ours),
        since_base(theirs),
        read_changes(git, repository, ours, theirs),
    )?;
    let texts = Texts {
        ours: &file.ours,
        theirs: &file.theirs,
        base: base.map(|base| base.lines),
    };
    let changes = Changes {
        ours: from_ours,
        theirs: from_theirs,
        between,
    };
    Ok(join(texts, &changes))
}

/// Le righe delle tre versioni, per raccontare un pezzo alla volta.
struct Described<'a> {
    ours: Vec<&'a [u8]>,
    theirs: Vec<&'a [u8]>,
    base: Vec<&'a [u8]>,
    encoding: TextEncoding,
}

impl<'a> Described<'a> {
    fn of(versions: &'a Versions) -> Self {
        let base = versions.base.as_ref().map(|base| lines_of(&base.bytes));
        Self {
            ours: lines_of(&versions.ours.bytes),
            theirs: lines_of(&versions.theirs.bytes),
            base: base.unwrap_or_default(),
            encoding: versions.encoding,
        }
    }

    fn describe(&self, piece: &Piece) -> ConflictPart {
        let text = |lines: &[&[u8]], range: &Range<usize>| {
            let lines = lines[range.clone()].iter();
            lines.map(|line| decode(line, self.encoding)).collect()
        };
        match piece {
            Piece::Same { ours } => ConflictPart::Same {
                lines: text(&self.ours, ours),
            },
            Piece::Joined { from, ours, theirs } => {
                let (ours, theirs) = (text(&self.ours, ours), text(&self.theirs, theirs));
                let (lines, other) = match from {
                    ConflictSide::Ours => (ours, theirs),
                    ConflictSide::Theirs => (theirs, ours),
                };
                ConflictPart::Joined {
                    from: *from,
                    lines,
                    other,
                }
            }
            Piece::Clash { ours, theirs, base } => ConflictPart::Clash {
                ours: text(&self.ours, ours),
                theirs: text(&self.theirs, theirs),
                base: base.as_ref().map(|base| text(&self.base, base)),
            },
        }
    }

    /// Il file, se dove le due versioni si scontrano si tiene sempre la stessa.
    fn favoring(&self, pieces: &[Piece], side: ConflictSide) -> Vec<u8> {
        let lines = pieces.iter().flat_map(|piece| {
            let (ours, theirs, side) = match piece {
                Piece::Same { ours } => return &self.ours[ours.clone()],
                Piece::Joined { from, ours, theirs } => (ours, theirs, *from),
                Piece::Clash { ours, theirs, .. } => (ours, theirs, side),
            };
            match side {
                ConflictSide::Ours => &self.ours[ours.clone()],
                ConflictSide::Theirs => &self.theirs[theirs.clone()],
            }
        });
        lines.copied().collect::<Vec<_>>().concat()
    }
}

/// Quello di più della metà delle righe che vanno a capo. Manca se non lo fa nessuna.
fn usual_ending(lines: &[&[u8]]) -> Option<LineEnding> {
    let ended = lines.iter().filter(|line| line.ends_with(b"\n"));
    let windows = ended.clone().filter(|line| line.ends_with(b"\r\n"));
    match (ended.count(), windows.count()) {
        (0, _) => None,
        (all, windows) if windows * 2 > all => Some(LineEnding::CrLf),
        _ => Some(LineEnding::Lf),
    }
}
