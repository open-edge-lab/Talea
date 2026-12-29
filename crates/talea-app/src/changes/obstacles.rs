//! File d'intralcio che Talea non può mettere da parte: decide l'utente che cosa farne.

use std::collections::BTreeSet;

use talea_core::{ErrorCode, OperationError, WorkTreeStatus};

use super::local_work::ChangedFiles;

/// I file ignorati non si possono mettere da parte: di solito sono tanti, o segreti. Se sono d'intralcio
/// decide l'utente dove spostarli.
pub fn refuse_ignored(
    in_the_way: &[String],
    status: &WorkTreeStatus,
) -> Result<(), OperationError> {
    let known = ChangedFiles::of(status).all();
    let ignored = in_the_way.iter().filter(|name| !is_among(name, &known));
    let ignored: Vec<_> = ignored.cloned().collect();
    if ignored.is_empty() {
        Ok(())
    } else {
        Err(still_in_the_way(&ignored))
    }
}

/// Vero se `name` è fra i file indicati, o se al suo posto c'è una cartella che ne contiene.
fn is_among(name: &str, known: &BTreeSet<&str>) -> bool {
    let is_inside = |file: &&str, folder: &str| {
        let rest = file.strip_prefix(folder);
        rest.is_some_and(|rest| rest.starts_with('/'))
    };
    known.contains(name)
        || known.iter().any(|file| is_inside(file, name))
        || known.iter().any(|file| is_inside(&name, file))
}

/// Con delle modifiche in stage git può rifiutarsi senza dire quali file sono d'intralcio: in quel caso
/// lo sono tutti.
pub fn or_every_change(files: Vec<String>, status: &WorkTreeStatus) -> Vec<String> {
    if !files.is_empty() {
        return files;
    }
    let changes = status.staged.iter().chain(&status.unstaged);
    let names: BTreeSet<_> = changes.map(|file| &file.path).collect();
    names.into_iter().cloned().collect()
}

/// File d'intralcio che Talea non può mettere da parte.
pub fn still_in_the_way(files: &[String]) -> OperationError {
    let detail = format!("these files would be overwritten: {}", files.join(", "));
    OperationError::new(ErrorCode::FilesInTheWay, detail)
}
