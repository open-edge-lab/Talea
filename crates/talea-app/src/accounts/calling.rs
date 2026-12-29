//! Chiamate a un servizio per conto di un account collegato.

use std::sync::Arc;
use std::time::Duration;

use talea_core::{ErrorCode, OperationError, SecretText, ServerAddress};
use talea_hosting::{Access, HostingError, HostingSite, ServiceCall, Talk};

use super::vault::Permit;
use super::{Accounts, SiteOf};
use crate::settings::KnownAccount;

/// Quanto deve durare ancora un permesso per fare una domanda.
const FOR_A_QUESTION: Duration = Duration::from_mins(1);

impl Accounts {
    /// Chiede qualcosa a un servizio per conto dell'account collegato. Se il permesso non vale più lo rinnova, e riprova
    /// una volta.
    pub async fn call<C: ServiceCall>(
        self: &Arc<Self>,
        server: &ServerAddress,
        call: &C,
    ) -> Result<C::Answer, OperationError> {
        let account = self.known(server).await?;
        let site = HostingSite::of(&account);
        let http = self.http()?;
        let talk = |token| Talk {
            http: &http,
            site: &site,
            token,
            pictures: &self.pictures,
        };
        let access = self.access(&site, FOR_A_QUESTION).await?;
        let first = call.make(talk(&access.token)).await;
        if !matches!(first, Err(HostingError::AccountNotAccepted { .. })) {
            return Ok(first?);
        }
        let Some(access) = self.renewed(&site, &access.token).await? else {
            self.is_no_longer_accepted(&access.token);
            return Ok(first?);
        };
        let second = call.make(talk(&access.token)).await;
        if matches!(second, Err(HostingError::AccountNotAccepted { .. })) {
            self.is_no_longer_accepted(&access.token);
        }
        Ok(second?)
    }

    /// Servizio che risponde su un server, se l'utente ci ha un account.
    pub async fn site(&self, server: &ServerAddress) -> Result<HostingSite, OperationError> {
        Ok(HostingSite::of(&self.known(server).await?))
    }

    async fn known(&self, server: &ServerAddress) -> Result<KnownAccount, OperationError> {
        let known = self.settings.known_accounts().await?;
        let found = known.into_iter().find(|account| account.server == *server);
        found.ok_or_else(|| {
            let detail = format!("no account is connected to {server}");
            OperationError::new(ErrorCode::AccountNotConnected, detail)
        })
    }

    /// Permesso che dura almeno un certo tempo.
    pub(super) async fn access(
        self: &Arc<Self>,
        site: &HostingSite,
        lasting: Duration,
    ) -> Result<Access, OperationError> {
        let Some(Permit { access, .. }) = self.permits.read(&site.server).await else {
            let detail = format!("the keychain has no account for {}", site.server);
            return Err(OperationError::new(ErrorCode::AccountNotAccepted, detail));
        };
        if !access.ends_within(lasting) && !self.was_refused(&access.token) {
            return Ok(access);
        }
        if let Some(access) = self.renewed(site, &access.token).await? {
            return Ok(access);
        }
        self.is_no_longer_accepted(&access.token);
        let server = site.server.host().to_owned();
        Err(HostingError::AccountNotAccepted { server }.into())
    }

    /// Un server non ha voluto questo token.
    pub fn is_no_longer_accepted(&self, token: &SecretText) {
        if !self.was_refused(token) {
            self.refused().push(token.clone());
        }
    }

    pub(super) fn was_refused(&self, token: &SecretText) -> bool {
        self.refused().contains(token)
    }
}
