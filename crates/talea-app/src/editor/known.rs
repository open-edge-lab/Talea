//! Editor che Talea sa riconoscere.

use std::env;
use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::EditorEnvironment;
use super::launch::Launch;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KnownEditor {
    VisualStudioCode,
    VsCodium,
    Cursor,
    Zed,
    SublimeText,
    NotepadPlusPlus,
    Notepad,
    TextEdit,
    GnomeTextEditor,
    Gedit,
    Kate,
    Mousepad,
}

/// Editor trovato sul PC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Editor {
    pub id: KnownEditor,
    /// Nome del prodotto, uguale in ogni lingua.
    pub name: &'static str,
}

/// Dove si trova un editor. Su Linux è un comando, altrove un percorso dentro la cartella dei programmi.
struct Place {
    id: KnownEditor,
    name: &'static str,
    location: &'static str,
}

const fn place(id: KnownEditor, name: &'static str, location: &'static str) -> Place {
    Place { id, name, location }
}

#[cfg(windows)]
const PLACES: &[Place] = &[
    place(
        KnownEditor::VisualStudioCode,
        "VS Code",
        "Microsoft VS Code/Code.exe",
    ),
    place(KnownEditor::VsCodium, "VSCodium", "VSCodium/VSCodium.exe"),
    place(KnownEditor::Cursor, "Cursor", "cursor/Cursor.exe"),
    place(KnownEditor::Zed, "Zed", "Zed/Zed.exe"),
    place(
        KnownEditor::SublimeText,
        "Sublime Text",
        "Sublime Text/sublime_text.exe",
    ),
    place(
        KnownEditor::NotepadPlusPlus,
        "Notepad++",
        "Notepad++/notepad++.exe",
    ),
    place(KnownEditor::Notepad, "Notepad", "System32/notepad.exe"),
];

#[cfg(target_os = "macos")]
const PLACES: &[Place] = &[
    place(
        KnownEditor::VisualStudioCode,
        "VS Code",
        "Visual Studio Code.app",
    ),
    place(KnownEditor::VsCodium, "VSCodium", "VSCodium.app"),
    place(KnownEditor::Cursor, "Cursor", "Cursor.app"),
    place(KnownEditor::Zed, "Zed", "Zed.app"),
    place(KnownEditor::SublimeText, "Sublime Text", "Sublime Text.app"),
    place(KnownEditor::TextEdit, "TextEdit", "TextEdit.app"),
];

/// Mai `xdg-open`: secondo il tipo del file potrebbe eseguirlo, invece di aprirlo.
#[cfg(not(any(windows, target_os = "macos")))]
const PLACES: &[Place] = &[
    place(KnownEditor::VisualStudioCode, "VS Code", "code"),
    place(KnownEditor::VsCodium, "VSCodium", "codium"),
    place(KnownEditor::Cursor, "Cursor", "cursor"),
    place(KnownEditor::Zed, "Zed", "zed"),
    place(KnownEditor::SublimeText, "Sublime Text", "subl"),
    place(
        KnownEditor::GnomeTextEditor,
        "GNOME Text Editor",
        "gnome-text-editor",
    ),
    place(KnownEditor::Gedit, "gedit", "gedit"),
    place(KnownEditor::Kate, "Kate", "kate"),
    place(KnownEditor::Mousepad, "Mousepad", "mousepad"),
];

/// Cartelle in cui si installano i programmi.
pub fn program_folders() -> Vec<PathBuf> {
    let within = |variable: &str, folder: &str| {
        env::var_os(variable).map(|base| PathBuf::from(base).join(folder))
    };
    let folders = if cfg!(windows) {
        vec![
            within("LOCALAPPDATA", "Programs"),
            within("ProgramFiles", ""),
            within("ProgramFiles(x86)", ""),
            within("SystemRoot", ""),
        ]
    } else {
        vec![
            Some("/Applications".into()),
            within("HOME", "Applications"),
            Some("/System/Applications".into()),
        ]
    };
    folders.into_iter().flatten().collect()
}

pub fn find_all(environment: &EditorEnvironment) -> impl Iterator<Item = (Editor, Launch)> {
    PLACES.iter().filter_map(|Place { id, name, location }| {
        let launch = find(environment, location)?;
        Some((Editor { id: *id, name }, launch))
    })
}

fn find(environment: &EditorEnvironment, location: &str) -> Option<Launch> {
    if cfg!(any(windows, target_os = "macos")) {
        let mut places = environment.program_folders.iter();
        let place = places.find_map(|folder| {
            let place = folder.join(location);
            place.exists().then_some(place)
        })?;
        return Some(if cfg!(windows) {
            Launch::Program(place)
        } else {
            Launch::Application(place)
        });
    }
    let folders = env::split_paths(&environment.path);
    let mut programs = folders
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(location));
    programs
        .find(|program| program.is_file())
        .map(Launch::Program)
}

/// Editor che lavorano dentro un terminale: avviati da qui resterebbero invisibili, in attesa.
const IN_A_TERMINAL: &[&str] = &[
    "vi", "vim", "nvim", "view", "ex", "ed", "nano", "pico", "micro", "hx", "helix", "kak", "joe",
    "jed", "ne", "mcedit", "tilde", "amp", "emacs", "less", "more", "cat",
];

/// Vero se un comando apre un editor da terminale. `emacs` ha anche una finestra sua, ma non dappertutto:
/// nel dubbio si chiede.
pub fn needs_a_terminal(command: &str) -> bool {
    let command = command.trim_start();
    // Un percorso con degli spazi è fra virgolette.
    let program = match command.chars().next() {
        Some(quote @ ('"' | '\'')) => command[1..].split(quote).next(),
        _ => command.split_whitespace().next(),
    };
    let name = program.map(|program| program.rsplit(['/', '\\']).next().unwrap_or(program));
    let Some(name) = name else {
        return true;
    };
    let name = Path::new(name).file_stem().unwrap_or_default();
    let name = name.to_string_lossy().to_lowercase();
    IN_A_TERMINAL.contains(&name.as_str())
}

#[cfg(test)]
mod tests {
    use super::needs_a_terminal;

    #[test]
    fn editors_of_the_terminal_are_recognised() {
        for command in [
            "vim",
            "/usr/bin/nvim -f",
            r#""C:\Program Files\Vim\vim91\vim.exe" -f"#,
            "'/opt/my tools/nano' -w",
            "emacs -nw",
            "",
            "  ",
        ] {
            assert!(needs_a_terminal(command), "{command}");
        }
        for command in [
            "code --wait",
            r#""C:/Program Files/Notepad++/notepad++.exe" -multiInst"#,
            "'C:/Program Files/Sublime Text/subl.exe' -w",
            "gvim",
            "notepad",
        ] {
            assert!(!needs_a_terminal(command), "{command}");
        }
    }
}
