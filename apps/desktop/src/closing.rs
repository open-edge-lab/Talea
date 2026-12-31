//! Domanda prima di chiudere la finestra, se nell'interfaccia c'è qualcosa che non è ancora stato salvato.

use std::sync::{Mutex, PoisonError};

use serde::Deserialize;
use tauri::{CloseRequestApi, Manager, State, Window};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

/// I testi li scrive l'interfaccia, che conosce la lingua.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClosingQuestion {
    title: String,
    explanation: String,
    yes: String,
    no: String,
}

/// Manca quando la finestra si può chiudere subito.
#[derive(Debug, Default)]
pub struct CurrentQuestion(Mutex<Option<ClosingQuestion>>);

// Un comando di Tauri riceve lo stato così.
#[expect(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn ask_before_closing(current: State<'_, CurrentQuestion>, question: Option<ClosingQuestion>) {
    // Un panico altrove non lascia questo valore a metà.
    *current.0.lock().unwrap_or_else(PoisonError::into_inner) = question;
}

/// La finestra resta aperta finché l'utente non risponde. Non passa dalla pagina: se quella si è bloccata, Talea si deve
/// poter chiudere lo stesso.
pub fn when_asked_to_close(window: &Window, closing: &CloseRequestApi) {
    let current = window.state::<CurrentQuestion>();
    let question = current.0.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(ClosingQuestion {
        title,
        explanation,
        yes,
        no,
    }) = question.clone()
    else {
        return;
    };
    closing.prevent_close();
    let asking = window.clone();
    let dialog = window.dialog().message(explanation);
    dialog
        .title(title)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(yes, no))
        .parent(window)
        .show(move |is_sure| {
            if is_sure && let Err(error) = asking.destroy() {
                tracing::error!(%error, "the window could not be closed");
            }
        });
}
