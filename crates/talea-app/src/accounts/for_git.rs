//! Gli account collegati, quando a farsi riconoscere è git.

use std::sync::Arc;
use std::time::Duration;

use talea_core::{HostingService, ServerAddress};

use super::Accounts;
use crate::network::Account;

/// Quanto deve durare ancora un permesso perché un comando di git lo usi. Può fare più di una domanda, e rinnovandolo nel
/// frattempo smetterebbe di valere.
const FOR_A_COMMAND: Duration = Duration::from_mins(15);

impl Accounts {
    /// Account collegato con cui git può farsi riconoscere da un server. Niente se l'utente ne vuole un altro.
    pub async fn for_git(
        self: &Arc<Self>,
        server: &ServerAddress,
        user: Option<&str>,
    ) -> Option<Account> {
        let known = self.settings.known_accounts().await.ok()?;
        let account = known.into_iter().find(|it| it.server == *server)?;
        // GitLab accetta qualsiasi nome insieme a un token, e consiglia questo.
        let usual = match account.service {
            HostingService::GitHub => account.person.login.as_str(),
            HostingService::GitLab => "oauth2",
        };
        let names = [usual, account.person.login.as_str()];
        let is_wanted =
            user.is_none_or(|user| names.iter().any(|name| name.eq_ignore_ascii_case(user)));
        if !is_wanted {
            return None;
        }
        let access = self.access(&account, FOR_A_COMMAND).await;
        let access = access
            .inspect_err(|error| tracing::warn!(%error, "an account cannot be used by git"))
            .ok()?;
        Some(Account {
            user: user.unwrap_or(usual).to_owned(),
            password: access.token,
        })
    }

    /// Server per cui c'è un account che vale, o che si può ancora rinnovare. Per ultimi quelli con l'indirizzo più lungo: uno può stare in una cartella
    /// di un altro, e git dà ragione all'ultimo.
    pub async fn servers(&self) -> Vec<ServerAddress> {
        let known = self.settings.known_accounts().await.unwrap_or_default();
        let mut servers = Vec::new();
        for account in known {
            let permit = self.permits.read(&account).await;
            if permit.is_some_and(|permit| self.can_be_used(&permit.access)) {
                servers.push(account.server);
            }
        }
        servers.sort_by_key(|server| server.to_string().len());
        servers
    }
}
