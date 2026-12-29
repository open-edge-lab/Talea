//! Rinuncia ad alcune righe di un file.

use talea_core::{ChosenFiles, OperationError};
use talea_git::{LineChoice, LineDiscard, Stamps, read_line_discard, write_work_file};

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
    let files = ChosenFiles::from(path.clone());
    let seen = Stamps::of(layout, [path]);
    let content = match read_line_discard(git, layout, choice).await? {
        LineDiscard::WholeFile => return discard_files(turn, &files).await,
        LineDiscard::Rewrite(content) => content,
    };
    let before = LocalWork::keep(turn, files, Scope::Files).await?;
    write_work_file(layout, path, &content, &seen)?;
    let written = Stamps::of(layout, [path]);
    let label = UndoLabel::DiscardLines {
        lines: choice.lines.count(),
    };
    let back = WorkReturn::prepare(turn, before, None).await?;
    let back = back.without_saved_since(turn, &written);
    let actions = vec![Inverse::RestoreWork(Box::new(back))];
    turn.journal().record(UndoStep::new(label, actions));
    Ok(())
}
