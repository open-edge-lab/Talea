//! Ciò che un'interfaccia sceglie quando avvia il motore.

use std::path::PathBuf;
use std::sync::Arc;

use talea_git::{Journal, SearchEnvironment};

use crate::accounts::{HostingServices, Vault};
use crate::browser::Browser;
use crate::changes::TrashCan;
use crate::editor::EditorEnvironment;
use crate::folder_access::FolderAccess;
use crate::settings::Settings;

/// Sta fra le preferenze, e non nel repository: lì lo può preparare chiunque.
const MOVING: &str = "moving";

#[derive(Debug)]
pub struct AppParts {
    pub search: SearchEnvironment,
    pub folder_access: FolderAccess,
    pub settings: Settings,
    pub trash: TrashCan,
    /// Dove si segnano i file che si stanno sostituendo, per rimetterli a posto se Talea si chiude a metà.
    pub journal: Journal,
    pub editors: EditorEnvironment,
    pub services: HostingServices,
    pub vault: Vault,
    pub browser: Browser,
    /// Cartella in cui tenere le immagini scaricate. Se manca si scaricano ogni volta.
    pub pictures: Option<PathBuf>,
    /// Programma con cui git fa le sue domande. Se manca non gli risponde nessuno.
    pub askpass: Option<PathBuf>,
}

impl AppParts {
    /// Con il git, il cestino e il portachiavi di questo PC.
    pub fn of_this_computer(folder_access: FolderAccess, settings: Settings) -> Self {
        let services = HostingServices::public();
        let journal = settings.folder().map(|folder| folder.join(MOVING));
        let (vault, browser) = if services.are_fake() {
            (Vault::forgetful(), Browser::Memory(Arc::default()))
        } else {
            (Vault::System, Browser::System)
        };
        Self {
            search: SearchEnvironment::from_process(),
            folder_access,
            settings,
            trash: TrashCan::System,
            journal: journal
                .as_deref()
                .map(Journal::in_folder)
                .unwrap_or_default(),
            editors: EditorEnvironment::of_this_computer(),
            services,
            vault,
            browser,
            pictures: None,
            askpass: None,
        }
    }

    #[must_use]
    pub fn keeping_pictures_in(self, folder: PathBuf) -> Self {
        Self {
            pictures: Some(folder),
            ..self
        }
    }

    /// Git farà le sue domande avviando questo stesso eseguibile, che deve cominciare con [`crate::ask_for_git`].
    #[must_use]
    pub fn asking_for_git(self) -> Self {
        Self {
            askpass: std::env::current_exe().ok(),
            ..self
        }
    }
}
