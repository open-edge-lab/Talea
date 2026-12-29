//! Gli account con cui l'utente si è fatto riconoscere da GitHub e GitLab.
//!
//! Il permesso sta solo nel portachiavi, e si legge ogni volta da lì: una finestra e un servizio possono essere aperti
//! insieme, e chi dei due lo rinnova toglie valore a quello di prima.

mod calling;
mod for_git;
mod pictures;
mod renewing;
mod services;
mod signing_in;
mod vault;

use std::sync::{Mutex, MutexGuard, PoisonError};

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{
    AccountState, ConnectedAccount, ErrorCode, HostingService, OperationError, SecretText,
    ServerAddress,
};
use talea_hosting::{
    Access, HostingSite, HttpClient, Pictures, ReadViewer, ServiceCall, SignInAnswer, Talk,
    ask_sign_in_code, await_sign_in,
};
use tokio_util::task::TaskTracker;

pub use self::pictures::PictureShelf;
pub use self::services::HostingServices;
use self::signing_in::SignInSlot;
pub use self::vault::Vault;
use self::vault::{Permit, Permits};
use crate::settings::{KnownAccount, Settings};

#[derive(Debug)]
pub struct Accounts {
    services: HostingServices,
    settings: Settings,
    permits: Permits,
    http: Mutex<Option<HttpClient>>,
    pictures: Pictures,
    shelf: PictureShelf,
    /// Token che un server non ha più accettato.
    refused: Mutex<Vec<SecretText>>,
    renewing: tokio::sync::Mutex<()>,
    /// Permessi chiesti e non ancora conservati.
    renewals: TaskTracker,
    signing_in: SignInSlot,
}

/// Codice da scrivere sul sito per collegare un account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SignInOffer {
    pub service: HostingService,
    pub code: String,
}

/// Com'è andato un accesso.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SignInOutcome {
    Connected {
        account: ConnectedAccount,
    },
    /// L'utente ha detto di no, sul sito.
    Refused,
    /// Il codice non vale più.
    Expired,
    /// L'utente ci ha ripensato, o ha cominciato un altro accesso.
    Interrupted,
}

impl Accounts {
    pub fn new(
        services: HostingServices,
        vault: Vault,
        settings: Settings,
        shelf: PictureShelf,
    ) -> Self {
        Self {
            services,
            settings,
            permits: Permits::new(vault),
            http: Mutex::default(),
            pictures: Pictures::default(),
            shelf,
            refused: Mutex::default(),
            renewing: tokio::sync::Mutex::default(),
            renewals: TaskTracker::new(),
            signing_in: SignInSlot::default(),
        }
    }

    pub async fn list(&self) -> Result<Vec<ConnectedAccount>, OperationError> {
        let mut accounts = Vec::new();
        for account in self.settings.known_accounts().await? {
            let permit = self.permits.read(&account).await;
            accounts.push(self.described(account, permit.as_ref()));
        }
        Ok(accounts)
    }

    fn described(&self, account: KnownAccount, permit: Option<&Permit>) -> ConnectedAccount {
        let state = match permit {
            Some(permit) if self.was_refused(&permit.access.token) => AccountState::NotAccepted,
            Some(permit) if permit.is_kept => AccountState::Valid,
            Some(_) => AccountState::UntilClosed,
            None => AccountState::NotAccepted,
        };
        let KnownAccount {
            service,
            server,
            person,
        } = account;
        ConnectedAccount {
            service,
            server,
            person,
            state,
        }
    }

    /// Servizi in cui l'utente ha un account.
    pub async fn sites(&self) -> Result<Vec<HostingSite>, OperationError> {
        let known = self.settings.known_accounts().await?;
        Ok(known.iter().map(HostingSite::of).collect())
    }

    /// Servizi in cui si entra con un codice, che l'utente li usi già o no.
    pub fn public_sites(&self) -> impl Iterator<Item = &HostingSite> {
        self.services.sites()
    }

    /// Chiede un codice da scrivere sul sito.
    pub async fn offer(&self, service: HostingService) -> Result<SignInOffer, OperationError> {
        let known = self.services.of(service).and_then(|site| {
            let app = self.services.app_at(site)?;
            Some((site, app))
        });
        let (site, app) = known.ok_or_else(|| {
            let detail = format!("{service:?} does not know this version of Talea");
            OperationError::new(ErrorCode::SignInNotAvailable, detail)
        })?;
        let code = ask_sign_in_code(&self.http()?, site, app).await?;
        let offer = SignInOffer {
            service,
            code: code.user_code.clone(),
        };
        self.signing_in.begin(site.clone(), code);
        Ok(offer)
    }

    /// Aspetta che l'utente confermi il codice.
    pub async fn await_answer(&self, user_code: &str) -> Result<SignInOutcome, OperationError> {
        let Some(current) = self.signing_in.current(user_code) else {
            return Ok(SignInOutcome::Interrupted);
        };
        let site = &current.site;
        let app = self.services.app_at(site).unwrap_or_default();
        let http = self.http()?;
        let answer = tokio::select! {
            answer = await_sign_in(&http, site, app, &current.code) => answer?,
            () = current.interruption.cancelled() => return Ok(SignInOutcome::Interrupted),
        };
        Ok(match answer {
            SignInAnswer::Confirmed(access) => {
                let account = self.connect(site, access).await?;
                SignInOutcome::Connected { account }
            }
            SignInAnswer::Refused => SignInOutcome::Refused,
            SignInAnswer::Expired => SignInOutcome::Expired,
        })
    }

    /// Rinuncia all'accesso in corso.
    pub fn interrupt(&self) {
        self.signing_in.interrupt();
    }

    /// Pagina in cui scrivere il codice dell'accesso in corso.
    pub fn sign_in_page(&self) -> Option<String> {
        self.signing_in.page()
    }

    /// Pagina con i permessi dati a Talea su un server.
    pub fn permissions_page(&self, server: &ServerAddress) -> Option<String> {
        let site = self.services.at_server(server)?;
        Some(site.permissions_page(self.services.app_at(site)?))
    }

    /// Collega un account con un permesso appena ricevuto, dopo aver chiesto di chi è.
    pub async fn connect(
        &self,
        site: &HostingSite,
        access: Access,
    ) -> Result<ConnectedAccount, OperationError> {
        let http = self.http()?;
        let talk = Talk {
            http: &http,
            site,
            token: &access.token,
            pictures: &self.pictures,
        };
        let person = ReadViewer.make(talk).await?;
        let account = KnownAccount {
            service: site.service,
            server: site.server.clone(),
            person,
        };
        let _reserved = self.reserve().await?;
        let before = self.known_at(&site.server).await?;
        self.refused().retain(|token| *token != access.token);
        let permit = self.permits.write(&account, access).await;
        if let Err(error) = self.settings.remember_account(account.clone()).await {
            let is_listed = before.is_some_and(|it| it.person.login == account.person.login);
            // Se no resterebbe nel portachiavi senza che nessuno lo sappia.
            if !is_listed && let Err(problem) = self.permits.remove(&account).await {
                tracing::warn!(%problem, "an account that nobody knows stays in the keychain");
            }
            return Err(error);
        }
        if let Some(before) = before.filter(|before| before.person.login != account.person.login)
            && let Err(error) = self.permits.remove(&before).await
        {
            // Non lo usa più nessuno: il suo posto è solo di quella persona.
            tracing::warn!(%error, "the account that was there before stays in the keychain");
        }
        Ok(self.described(account, Some(&permit)))
    }

    /// Dimentica un account e il suo permesso. Se il portachiavi non si lascia cambiare l'account resta, e si può
    /// riprovare.
    pub async fn disconnect(&self, server: ServerAddress) -> Result<(), OperationError> {
        let _reserved = self.reserve().await?;
        if let Some(account) = self.known_at(&server).await? {
            self.permits.remove(&account).await?;
        }
        self.settings.forget_account(server).await
    }

    async fn known_at(
        &self,
        server: &ServerAddress,
    ) -> Result<Option<KnownAccount>, OperationError> {
        let known = self.settings.known_accounts().await?;
        Ok(known.into_iter().find(|account| account.server == *server))
    }

    /// I certificati del computer si leggono solo se servono.
    fn http(&self) -> Result<HttpClient, OperationError> {
        let mut http = self.http.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(http) = &*http {
            return Ok(http.clone());
        }
        Ok(http.insert(HttpClient::new()?).clone())
    }

    fn refused(&self) -> MutexGuard<'_, Vec<SecretText>> {
        self.refused.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

trait SiteOf {
    fn of(account: &KnownAccount) -> Self;
}

impl SiteOf for HostingSite {
    fn of(account: &KnownAccount) -> Self {
        Self {
            service: account.service,
            server: account.server.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
