//! Rinuncia ad alcune righe di un file.

use talea_core::{ChosenFiles, ErrorCode, OperationError};
use talea_git::{LineChoice, LineDiscard, Purpose, SavedFiles, read_line_discard, write_work_file};

use super::{ChangeTurn, discard_files};
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Riscrive il file di lavoro senza le righe scelte. Se sono tutto ciò che lo distingue, scarta lui.
pub async fn discard_chosen_lines(
    turn: &ChangeTurn,
    choice: LineChoice<'_>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let path = choice.file.path;
    let files = ChosenFiles::try_from(vec![path.clone()])
        .map_err(|error| OperationError::new(ErrorCode::Internal, error.to_string()))?;
    let content = match read_line_discard(git, layout, choice).await? {
        LineDiscard::WholeFile => return discard_files(turn, &files).await,
        LineDiscard::Rewrite(content) => content,
    };
    let before = SavedFiles::read(git, layout, &files, Purpose::Keep).await?;
    write_work_file(layout, path, &content)?;
    let after = SavedFiles::read(git, layout, &files, Purpose::Recognise).await?;
    let label = UndoLabel::DiscardLines {
        lines: choice.lines.count(),
    };
    let back = Inverse::RestoreFiles {
        files,
        before,
        after,
    };
    turn.journal().record(UndoStep::new(label, vec![back]));
    Ok(())
}
