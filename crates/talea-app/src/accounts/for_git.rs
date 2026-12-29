//! Gli account collegati, quando a farsi riconoscere è git.

use std::sync::Arc;
use std::time::Duration;

use talea_core::{AccountState, HostingService, ServerAddress};
use talea_git::AccountPlace;
use talea_hosting::HostingSite;

use super::{Accounts, SiteOf};
use crate::network::Account;

/// Quanto deve durare ancora un permesso perché un comando di git lo usi. Può fare più di una domanda, e rinnovandolo nel
/// frattempo smetterebbe di valere.
const FOR_A_COMMAND: Duration = Duration::from_mins(15);

impl Accounts {
    /// Account collegato con cui git può farsi riconoscere in un posto. Niente se l'utente ne vuole un altro.
    pub async fn for_git(
        self: &Arc<Self>,
        place: &AccountPlace,
        user: Option<&str>,
    ) -> Option<Account> {
        let known = self.settings.known_accounts().await.ok()?;
        let account = known.into_iter().find(|it| place.is_at(&it.server))?;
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
        let access = self.access(&HostingSite::of(&account), FOR_A_COMMAND).await;
        let access = access
            .inspect_err(|error| tracing::warn!(%error, "an account cannot be used by git"))
            .ok()?;
        Some(Account {
            user: user.unwrap_or(usual).to_owned(),
            password: access.token,
        })
    }

    /// Server per cui c'è già un account: gli altri portachiavi non devono aprire finestre per chiederne uno.
    pub async fn servers(&self) -> Vec<ServerAddress> {
        let known = self.settings.known_accounts().await.unwrap_or_default();
        let mut servers = Vec::new();
        for account in known {
            let permit = self.permits.read(&account.server).await;
            let account = self.described(account, permit.as_ref());
            if account.state != AccountState::NotAccepted {
                servers.push(account.server);
            }
        }
        servers
    }
}
