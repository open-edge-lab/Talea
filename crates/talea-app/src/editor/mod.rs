//! Editor con cui modificare un file in conflitto: quello che l'utente ha scelto in git o, se da qui non
//! si può usare, uno fra quelli trovati sul PC.

mod known;
mod launch;

use std::ffi::OsString;
use std::path::PathBuf;

use talea_core::{ErrorCode, OperationError, RepositoryLayout};
use talea_git::{Git, read_editor};

pub use self::known::{Editor, KnownEditor};
pub(crate) use self::launch::Launch;
use crate::settings::Settings;

/// Dove cercare gli editor. Nelle prove prende il posto del PC.
#[derive(Debug, Clone, Default)]
pub struct EditorEnvironment {
    /// Valore della variabile PATH.
    pub path: OsString,
    /// Cartelle in cui si installano i programmi.
    pub program_folders: Vec<PathBuf>,
    /// Comandi scelti dall'utente con le variabili che anche git considera.
    pub git_editor: Option<String>,
    pub visual: Option<String>,
    pub editor: Option<String>,
}

impl EditorEnvironment {
    pub fn of_this_computer() -> Self {
        let text = |name: &str| std::env::var(name).ok();
        Self {
            path: std::env::var_os("PATH").unwrap_or_default(),
            program_folders: known::program_folders(),
            git_editor: text("GIT_EDITOR"),
            visual: text("VISUAL"),
            editor: text("EDITOR"),
        }
    }

    /// Editor trovati sul PC, dai più usati.
    pub fn found(&self) -> Vec<Editor> {
        known::find_all(self).map(|(editor, _)| editor).collect()
    }

    /// Editor dell'utente. Se non se ne conosce uno adatto, bisogna chiederglielo.
    pub(crate) async fn choose(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        settings: &Settings,
    ) -> Result<Launch, OperationError> {
        // Nell'ordine in cui li considera git.
        let configured = read_editor(git, repository).await?;
        let commands = [&self.git_editor, &configured, &self.visual, &self.editor];
        let command = commands.into_iter().flatten().next();
        if let Some(command) = command.filter(|command| !known::needs_a_terminal(command)) {
            return Ok(Launch::Command {
                shell: git.installation().shell(),
                path: git.installation().path().to_owned(),
                command: command.clone(),
            });
        }
        let chosen = settings.editor().await?;
        let mut found = known::find_all(self);
        found
            .find(|(editor, _)| Some(editor.id) == chosen)
            .map(|(_, launch)| launch)
            .ok_or_else(|| {
                let detail = "the user has not chosen an editor that opens in its own window";
                OperationError::new(ErrorCode::EditorUnknown, detail)
            })
    }
}
