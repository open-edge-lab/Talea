//! Rinnovo di un permesso. Quello di GitHub vale una volta sola: chiederlo due volte farebbe perdere l'accesso.

use std::sync::Arc;

use talea_core::{ErrorCode, OperationError, SecretText};
use talea_hosting::{Access, HostingSite, renew};

use super::Accounts;
use super::vault::Permit;

/// File che tiene riservato chi rinnova, anche fra due Talea aperte insieme.
const LOCK: &str = "accounts.lock";

impl Accounts {
    /// Permesso nuovo al posto di `old`. Niente se il servizio non lo dà: bisogna collegarsi di nuovo.
    ///
    /// Una volta chiesto va conservato, anche se chi lo voleva se n'è andato: il vecchio non vale più.
    pub(super) async fn renewed(
        self: &Arc<Self>,
        site: &HostingSite,
        old: &SecretText,
    ) -> Result<Option<Access>, OperationError> {
        let (accounts, site, old) = (Arc::clone(self), site.clone(), old.clone());
        let renewing = tokio::spawn(async move { accounts.renew(&site, &old).await });
        renewing
            .await
            .map_err(|error| OperationError::new(ErrorCode::Internal, error.to_string()))?
    }

    async fn renew(
        &self,
        site: &HostingSite,
        old: &SecretText,
    ) -> Result<Option<Access>, OperationError> {
        let _turn = self.renewing.lock().await;
        let _others = self.settings.reserve(LOCK).await?;
        let Some(Permit { access, .. }) = self.permits.read(&site.server).await else {
            return Ok(None);
        };
        if access.token != *old {
            // Nel frattempo lo ha già fatto qualcun altro.
            return Ok(Some(access));
        }
        let app = self.services.app_at(site);
        let (Some(renewal), Some(app)) = (&access.renewal, app) else {
            return Ok(None);
        };
        let Some(access) = renew(&self.http()?, site, app, renewal).await? else {
            return Ok(None);
        };
        Ok(Some(self.permits.write(&site.server, access).await.access))
    }
}
