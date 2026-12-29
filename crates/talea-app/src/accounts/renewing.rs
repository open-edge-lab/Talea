//! Rinnovo di un permesso. Quello di GitHub vale una volta sola: chiederlo due volte farebbe perdere l'accesso.

use std::fs::File;
use std::sync::Arc;

use talea_core::{ErrorCode, OperationError, SecretText};
use talea_hosting::{Access, HostingSite, renew};
use tokio::sync::MutexGuard;

use super::vault::Permit;
use super::{Accounts, SiteOf};
use crate::settings::KnownAccount;

/// File che tiene riservato chi cambia un permesso, anche fra due Talea aperte insieme.
const LOCK: &str = "accounts.lock";

/// Finché esiste, nessun altro cambia i permessi.
pub struct Reserved<'a> {
    _turn: MutexGuard<'a, ()>,
    _others: Option<File>,
}

impl Accounts {
    /// Un permesso si cambia uno alla volta: chi si scollega mentre arriva quello nuovo lo ritroverebbe nel portachiavi.
    pub(super) async fn reserve(&self) -> Result<Reserved<'_>, OperationError> {
        Ok(Reserved {
            _turn: self.renewing.lock().await,
            _others: self.settings.reserve(LOCK).await?,
        })
    }

    /// Permesso nuovo al posto di `old`. Niente se il servizio non lo dà: bisogna collegarsi di nuovo.
    ///
    /// Una volta chiesto va conservato, anche se chi lo voleva se n'è andato: il vecchio non vale più.
    pub(super) async fn renewed(
        self: &Arc<Self>,
        account: &KnownAccount,
        old: &SecretText,
    ) -> Result<Option<Access>, OperationError> {
        let (accounts, account, old) = (Arc::clone(self), account.clone(), old.clone());
        let renewing = async move { accounts.renew(&account, &old).await };
        self.renewals
            .spawn(renewing)
            .await
            .map_err(|error| OperationError::new(ErrorCode::Internal, error.to_string()))?
    }

    /// Aspetta i permessi in arrivo. Da chiamare prima di chiudere Talea: il vecchio non vale più, e quello nuovo non lo
    /// conserverebbe nessuno.
    pub async fn finish_renewals(&self) {
        self.renewals.close();
        self.renewals.wait().await;
    }

    async fn renew(
        &self,
        account: &KnownAccount,
        old: &SecretText,
    ) -> Result<Option<Access>, OperationError> {
        let _reserved = self.reserve().await?;
        let Some(Permit { access, .. }) = self.permits.read(account).await else {
            return Ok(None);
        };
        if access.token != *old {
            // Nel frattempo lo ha già fatto qualcun altro.
            return Ok(Some(access));
        }
        let site = HostingSite::of(account);
        let app = self.services.app_at(&site);
        let (Some(renewal), Some(app)) = (&access.renewal, app) else {
            return Ok(None);
        };
        let Some(access) = renew(&self.http()?, &site, app, renewal).await? else {
            self.is_no_longer_accepted(renewal);
            return Ok(None);
        };
        Ok(Some(self.permits.write(account, access).await.access))
    }
}
