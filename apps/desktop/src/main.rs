//! Finestra desktop: mostra l'interfaccia e ne inoltra le chiamate al motore.

// In versione definitiva Windows non deve aprire anche una console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod closing;
mod watching;

use std::error::Error;
use std::process::ExitCode;

use serde_json::Value;
use talea_app::{
    App, AppFolders, AppParts, FolderAccess, Settings, ask_for_git, start_logging,
    stop_starting_programs,
};
use talea_core::{AppError, product};
use tauri::async_runtime::block_on;
use tauri::{AppHandle, Manager, RunEvent, State, WindowEvent};

const MAIN_WINDOW: &str = "main";

fn main() -> Result<ExitCode, Box<dyn Error>> {
    if let Some(code) = ask_for_git() {
        return Ok(code);
    }
    let folders = AppFolders::prepare(std::env::var_os(product::HOME_VARIABLE))?;
    let _logs = start_logging(&folders.logs(), "desktop")?;
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|handle, _, _| {
            show_window(handle);
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(App::new(
            AppParts::of_this_computer(
                FolderAccess::Everywhere,
                Settings::in_folder(folders.settings()),
            )
            .asking_for_git()
            .keeping_pictures_in(folders.pictures()),
        ))
        .manage(watching::CurrentWatch::default())
        .manage(closing::CurrentQuestion::default())
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                closing::when_asked_to_close(window, api);
            }
        })
        .invoke_handler(tauri::generate_handler![
            call_operation,
            watching::watch_repository,
            watching::unwatch_repository,
            closing::ask_before_closing
        ])
        .build(tauri::generate_context!())?
        .run(|handle, event| {
            if matches!(event, RunEvent::Exit) {
                // La finestra è già chiusa. Una modifica in corso deve finire, o resterebbe a metà.
                block_on(handle.state::<App>().finish_changes());
                stop_starting_programs();
            }
        });
    Ok(ExitCode::SUCCESS)
}

/// Unico punto di passaggio per le operazioni del motore.
#[tauri::command]
async fn call_operation(
    app: State<'_, App>,
    name: String,
    input: Value,
) -> Result<Value, AppError> {
    app.call(&name, input).await
}

/// Avviare Talea una seconda volta riporta in primo piano la finestra già aperta.
fn show_window(handle: &AppHandle) {
    let Some(window) = handle.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    if let Err(error) = window.unminimize().and_then(|()| window.set_focus()) {
        tracing::warn!(%error, "the window could not be brought to the front");
    }
}
