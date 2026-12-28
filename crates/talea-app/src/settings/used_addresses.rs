//! Indirizzi di remoti che l'utente ha già usato, repository per repository.

use serde::{Deserialize, Serialize};
use talea_core::{OperationError, RepositoryLayout};

use super::{Settings, Stored};

const MOST_REMEMBERED: usize = 200;

/// Se l'indirizzo cambia bisogna ricominciare.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsedAddress {
    path: String,
    url: String,
}

impl UsedAddress {
    fn new(layout: &RepositoryLayout, url: &str) -> Self {
        Self {
            path: layout.root().to_string_lossy().into_owned(),
            url: url.to_owned(),
        }
    }
}

/// Che cosa ne ha già fatto. Ricevere da un posto non vuol dire sapere che ciò che si invia finisce lì.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Usage {
    /// Da qui in poi Talea può chiedergli da sé se c'è qualcosa di nuovo.
    Receiving,
    /// Da qui in poi si può inviare senza mostrarglielo.
    Sending,
}

impl Usage {
    fn known(self, stored: &Stored) -> &[UsedAddress] {
        match self {
            Self::Receiving => &stored.connected,
            Self::Sending => &stored.confirmed,
        }
    }

    fn list(self, stored: &mut Stored) -> &mut Vec<UsedAddress> {
        match self {
            Self::Receiving => &mut stored.connected,
            Self::Sending => &mut stored.confirmed,
        }
    }
}

impl Settings {
    pub(crate) async fn has_used(
        &self,
        layout: &RepositoryLayout,
        url: &str,
        usage: Usage,
    ) -> Result<bool, OperationError> {
        let asked = UsedAddress::new(layout, url);
        self.read(move |stored| usage.known(stored).contains(&asked))
            .await
    }

    pub(crate) async fn remember_use(
        &self,
        layout: &RepositoryLayout,
        url: &str,
        usage: Usage,
    ) -> Result<(), OperationError> {
        // Quasi sempre lo sa già, e il file non va riscritto.
        if self.has_used(layout, url, usage).await? {
            return Ok(());
        }
        let used = UsedAddress::new(layout, url);
        self.change(move |stored| {
            let known = usage.list(stored);
            known.insert(0, used);
            known.truncate(MOST_REMEMBERED);
            Ok(())
        })
        .await
    }
}
