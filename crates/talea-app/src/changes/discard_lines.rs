//! Rinuncia ad alcune righe di un file.

use talea_core::{ChosenFiles, ErrorCode, OperationError};
use talea_git::{LineChoice, LineDiscard, read_line_discard, write_work_file};

use super::local_work::{LocalWork, Scope};
use super::work_return::WorkReturn;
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
    let before = LocalWork::keep(turn, files, Scope::Files).await?;
    write_work_file(layout, path, &content)?;
    let label = UndoLabel::DiscardLines {
        lines: choice.lines.count(),
    };
    let back = WorkReturn::prepare(turn, before, None).await?;
    let actions = vec![Inverse::RestoreWork(Box::new(back))];
    turn.journal().record(UndoStep::new(label, actions));
    Ok(())
}
