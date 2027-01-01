//! Un file in conflitto, diviso dove le due versioni si scontrano.
//!
//! Le versioni vengono dallo stage: i segni che si trovano nel file possono far parte del testo, e l'utente può averli
//! già toccati.

mod changes;
mod encoding;
mod joining;
mod versions;
mod written;

use std::future::ready;
use std::ops::Range;

use talea_core::{
    ConflictContent, ConflictPart, ConflictSide, LineEnding, RepositoryLayout, RepositoryPath,
    TextEncoding, WholeReason,
};

use self::changes::{Comparison, compare};
use self::encoding::decode;
pub(crate) use self::encoding::encode;
use self::joining::{Changes, Piece, Texts, can_be_divided, join};
pub(crate) use self::versions::Versions;
use self::versions::{kind_of, lines_of, source_of};
pub(crate) use self::written::Written;
use crate::chosen_versions::ChosenVersions;
use crate::conflict_state::ConflictState;
use crate::conflicts::is_merged_by_line;
use crate::error::GitError;
use crate::hand_written::is_as_shown;
use crate::hashing::{Purpose, hash_as_registered};
use crate::runner::Git;
use crate::staged_file::{BASE, OURS, SETTLED, StagedFile, THEIRS};
use crate::work_file::WorkFile;

/// Con più pezzi di così nessuno sceglierebbe uno per uno, e la pagina che li mostra tutti si bloccherebbe.
const MOST_PIECES: usize = 4_000;

/// Contenuto di un file in conflitto, anche se è già stato risolto.
pub async fn read_conflict_content(
    git: &Git,
    repository: &RepositoryLayout,
    path: &RepositoryPath,
) -> Result<ConflictContent, GitError> {
    // Il tempo se ne va avviando programmi, uno alla volta: si avviano solo quelli che servono, e nessuno aspetta ciò di
    // cui può fare a meno.
    let (state, is_merged) = tokio::join!(
        ConflictState::read(git, repository, path),
        is_merged_by_line(git, repository, path),
    );
    let state = state?;
    let conflict = state.versions(git, repository).await?;
    let versions = Versions::read(git, repository, &conflict, ready(is_merged));
    let versions = async { versions.await?.map_err(Stop::Whole) };
    // Se poi il file si può scegliere solo intero, il confronto si ferma dov'è: conta il motivo, non com'è andato.
    let comparisons = async { Ok(Comparisons::read(git, repository, &conflict).await) };
    let (versions, comparisons) = match tokio::try_join!(versions, comparisons) {
        Ok(both) => both,
        Err(Stop::Whole(reason)) => {
            return whole(git, repository, &state, &conflict, reason).await;
        }
        Err(Stop::Failed(error)) => return Err(error),
    };
    let written = Written::read(repository, path)?;
    let file = Described::of(&versions);
    let pieces = split(git, repository, &versions, &file, &comparisons?).await?;
    if pieces.len() > MOST_PIECES {
        return whole(git, repository, &state, &conflict, WholeReason::TooLarge).await;
    }
    let chosen =
        [ConflictSide::Ours, ConflictSide::Theirs].map(|side| file.favoring(&pieces, side));
    let [ours, theirs] = &chosen;
    let is_known = written.shows_only(ours, theirs)
        || written.is_one_of(&versions)
        || chosen.iter().any(|text| written.is_like(text));
    let is_written_by_hand = !is_known && !written.shows_both(git, repository, &versions).await?;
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

/// Perché non si finisce di leggere un file diviso in parti.
enum Stop {
    Whole(WholeReason),
    Failed(GitError),
}

impl From<GitError> for Stop {
    fn from(error: GitError) -> Self {
        Self::Failed(error)
    }
}

/// Che cosa hanno cambiato le due parti della versione di partenza. Manca se non c'era.
struct Comparisons(Option<[Comparison; 2]>);

impl Comparisons {
    /// Basta sapere quali sono le versioni, e non serve averle lette.
    async fn read(
        git: &Git,
        repository: &RepositoryLayout,
        conflict: &StagedFile,
    ) -> Result<Self, GitError> {
        let objects = [BASE, OURS, THEIRS].map(|number| conflict.version(number));
        let [Some(base), Some(ours), Some(theirs)] = objects else {
            return Ok(Self(None));
        };
        let (ours, theirs) = tokio::try_join!(
            compare(git, repository, base.object, ours.object),
            compare(git, repository, base.object, theirs.object),
        )?;
        Ok(Self(Some([ours, theirs])))
    }
}

async fn split(
    git: &Git,
    repository: &RepositoryLayout,
    versions: &Versions,
    file: &Described<'_>,
    comparisons: &Comparisons,
) -> Result<Vec<Piece>, GitError> {
    let (base, ours, theirs) = (file.base.len(), file.ours.len(), file.theirs.len());
    let mut changes = Changes::default();
    if let Comparisons(Some([from_ours, from_theirs])) = comparisons {
        changes.ours = from_ours.changes(base, ours)?;
        changes.theirs = from_theirs.changes(base, theirs)?;
    }
    let texts = Texts {
        ours: &file.ours,
        theirs: &file.theirs,
        base: versions.base.as_ref().map(|_| base),
    };
    let pieces = join(texts, &changes);
    if !can_be_divided(texts, &pieces) {
        return Ok(pieces);
    }
    let objects = (versions.ours.object, versions.theirs.object);
    let between = compare(git, repository, objects.0, objects.1).await?;
    changes.between = Some(between.changes(ours, theirs)?);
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
