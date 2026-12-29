//! Gli account collegati. Qui c'è solo di chi sono: il permesso sta nel portachiavi.

use serde::{Deserialize, Serialize};
use talea_core::{HostingService, OperationError, Person, ServerAddress};

use super::Settings;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownAccount {
    pub service: HostingService,
    pub server: ServerAddress,
    pub person: Person,
}

impl Settings {
    /// Dal primo collegato. Ciò che questa versione di Talea non conosce si ignora.
    pub(crate) async fn known_accounts(&self) -> Result<Vec<KnownAccount>, OperationError> {
        self.read(|stored| {
            let accounts = stored.accounts.iter().cloned();
            accounts
                .filter_map(|account| serde_json::from_value(account).ok())
                .collect()
        })
        .await
    }

    /// Ricorda un account, al posto di quello che c'era per lo stesso server.
    pub(crate) async fn remember_account(
        &self,
        account: KnownAccount,
    ) -> Result<(), OperationError> {
        self.change(move |stored| {
            let position = stored.position_of(&account.server);
            let account = serde_json::to_value(account)?;
            match position {
                Some(position) => stored.accounts[position] = account,
                None => stored.accounts.push(account),
            }
            Ok(())
        })
        .await
    }

    pub(crate) async fn forget_account(&self, server: ServerAddress) -> Result<(), OperationError> {
        self.change(move |stored| {
            if let Some(position) = stored.position_of(&server) {
                stored.accounts.remove(position);
            }
            Ok(())
        })
        .await
    }
}

impl super::Stored {
    fn position_of(&self, server: &ServerAddress) -> Option<usize> {
        let mut accounts = self.accounts.iter();
        accounts.position(|account| account["server"].as_str() == Some(server.as_str()))
    }
}
