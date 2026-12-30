//! Il portachiavi in cui stanno i permessi di GitHub e GitLab.
//!
//! Quello del sistema può mancare, per esempio su un server Linux: allora un permesso vale finché Talea resta aperta, e
//! l'utente lo deve sapere.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use keyring::Entry;
use talea_core::{ErrorCode, OperationError, SecretText, product};
use talea_hosting::Access;

use crate::settings::KnownAccount;

#[derive(Debug, Clone)]
pub enum Vault {
    /// Quello del sistema.
    System,
    /// Uno finto, per le prove automatiche. Le copie lo condividono, come due Talea aperte insieme.
    Memory(Arc<MemoryVault>),
    /// Un computer che non ne ha.
    Missing,
}

#[derive(Debug, Default)]
pub struct MemoryVault {
    secrets: Mutex<HashMap<String, SecretText>>,
    is_locked: AtomicBool,
    is_read_only: AtomicBool,
}

impl MemoryVault {
    /// Da qui in poi non risponde, come quello di un computer che aspetta una password.
    pub fn set_locked(&self, is_locked: bool) {
        self.is_locked.store(is_locked, Ordering::Relaxed);
    }

    /// Da qui in poi non si lascia cambiare.
    pub fn set_read_only(&self, is_read_only: bool) {
        self.is_read_only.store(is_read_only, Ordering::Relaxed);
    }

    pub fn secrets(&self) -> MutexGuard<'_, HashMap<String, SecretText>> {
        self.secrets.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Con che nome un permesso sta nel portachiavi, come `giulia@https://github.com`. Ogni persona ha il suo: collegandosi
/// con un altro account non si trova mai quello di prima.
fn place_of(account: &KnownAccount) -> String {
    format!("{}@{}", account.person.login, account.server)
}

#[derive(Debug, thiserror::Error)]
#[error("the keychain of this computer cannot be used: {reason}")]
struct VaultError {
    reason: String,
    /// Vero se c'è, ma aspetta che l'utente lo apra.
    is_locked: bool,
}

impl VaultError {
    fn new(reason: &impl ToString) -> Self {
        Self {
            reason: reason.to_string(),
            is_locked: false,
        }
    }
}

impl From<keyring::Error> for VaultError {
    fn from(error: keyring::Error) -> Self {
        let is_locked = match error {
            keyring::Error::NoStorageAccess(_) => true,
            // Su macOS dice così anche quando l'utente non lo ha aperto, o ha risposto di no.
            keyring::Error::PlatformFailure(_) => cfg!(target_os = "macos"),
            _ => false,
        };
        Self {
            is_locked,
            ..Self::new(&error)
        }
    }
}

impl Vault {
    /// Un portachiavi che dura quanto la prova.
    pub fn forgetful() -> Self {
        Self::Memory(Arc::default())
    }

    async fn read(&self, place: &str) -> Result<Option<SecretText>, VaultError> {
        self.use_entry(place, |entry| match entry.get_secret() {
            Ok(secret) => Ok(String::from_utf8(secret).ok().map(SecretText::new)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error),
        })
        .await
        .unwrap_or_else(|secrets| Ok(secrets.get(place).cloned()))
    }

    async fn write(&self, place: &str, secret: &SecretText) -> Result<(), VaultError> {
        self.refuse_if_read_only()?;
        let kept = secret.clone();
        self.use_entry(place, move |entry| {
            entry.set_secret(kept.reveal().as_bytes())
        })
        .await
        .unwrap_or_else(|mut secrets| {
            secrets.insert(place.to_owned(), secret.clone());
            Ok(())
        })
    }

    async fn remove(&self, place: &str) -> Result<(), VaultError> {
        self.refuse_if_read_only()?;
        self.use_entry(place, |entry| match entry.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            removed => removed,
        })
        .await
        .unwrap_or_else(|mut secrets| {
            secrets.remove(place);
            Ok(())
        })
    }

    fn refuse_if_read_only(&self) -> Result<(), VaultError> {
        match self {
            Self::Memory(vault) if vault.is_read_only.load(Ordering::Relaxed) => {
                Err(VaultError::new(&"it cannot be changed"))
            }
            _ => Ok(()),
        }
    }

    /// Lavora con il portachiavi del sistema, o restituisce quello finto. Il primo può rispondere lentamente, o fare
    /// una domanda all'utente: fuori dai thread asincroni.
    async fn use_entry<T: Send + 'static>(
        &self,
        place: &str,
        work: impl FnOnce(&Entry) -> keyring::Result<T> + Send + 'static,
    ) -> Result<Result<T, VaultError>, MutexGuard<'_, HashMap<String, SecretText>>> {
        match self {
            Self::Memory(vault) if vault.is_locked.load(Ordering::Relaxed) => Ok(Err(VaultError {
                is_locked: true,
                ..VaultError::new(&"it is locked")
            })),
            Self::Memory(vault) => Err(vault.secrets()),
            Self::Missing => Ok(Err(VaultError::new(&"there is none"))),
            Self::System => {
                let place = place.to_owned();
                let worked = tokio::task::spawn_blocking(move || {
                    Entry::new(product::NAME, &place).and_then(|entry| work(&entry))
                });
                Ok(match worked.await {
                    Ok(done) => done.map_err(VaultError::from),
                    Err(error) => Err(VaultError::new(&error)),
                })
            }
        }
    }
}

/// Permessi dell'utente, uno per account.
#[derive(Debug)]
pub struct Permits {
    vault: Vault,
    /// Quelli che non è stato possibile mettere nel portachiavi.
    loose: Mutex<HashMap<String, Access>>,
}

/// Un permesso, e dove si trova.
#[derive(Debug, Clone)]
pub struct Permit {
    pub access: Access,
    /// Falso se chiudendo Talea si perde.
    pub is_kept: bool,
}

impl Permits {
    pub fn new(vault: Vault) -> Self {
        Self {
            vault,
            loose: Mutex::default(),
        }
    }

    /// Lo cerca ogni volta nel portachiavi: un'altra Talea può averlo appena rinnovato.
    pub async fn read(&self, account: &KnownAccount) -> Option<Permit> {
        let place = place_of(account);
        let loose = self.loose().get(&place).cloned();
        if let Some(access) = loose {
            return Some(Permit {
                access,
                is_kept: false,
            });
        }
        match self.vault.read(&place).await {
            Ok(secret) => Some(Permit {
                access: Access::from_secret(&secret?)?,
                is_kept: true,
            }),
            Err(error) => {
                tracing::warn!(%error, "an account could not be read");
                None
            }
        }
    }

    pub async fn write(&self, account: &KnownAccount, access: Access) -> Permit {
        let place = place_of(account);
        let is_kept = match self.vault.write(&place, &access.to_secret()).await {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(%error, "an account is only kept in memory");
                false
            }
        };
        let mut loose = self.loose();
        if is_kept {
            loose.remove(&place);
        } else {
            loose.insert(place, access.clone());
        }
        Permit { access, is_kept }
    }

    /// Non riesce se il permesso resta nel portachiavi, o se può restarci: uno bloccato non dice che cosa contiene.
    pub async fn remove(&self, account: &KnownAccount) -> Result<(), OperationError> {
        let place = place_of(account);
        let is_loose = self.loose().remove(&place).is_some();
        let Err(error) = self.vault.remove(&place).await else {
            return Ok(());
        };
        tracing::warn!(%error, "an account could not be removed");
        // Uno rimasto solo in memoria non aveva potuto sostituirne uno più vecchio, che può essere ancora lì.
        let may_be_there = async || match self.vault.read(&place).await {
            Ok(found) => found.is_some(),
            Err(error) => error.is_locked,
        };
        if matches!(self.vault, Vault::Missing) || (is_loose && !may_be_there().await) {
            return Ok(());
        }
        Err(OperationError::new(
            ErrorCode::KeychainUnavailable,
            error.to_string(),
        ))
    }

    fn loose(&self) -> MutexGuard<'_, HashMap<String, Access>> {
        self.loose.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
