//! Il portachiavi in cui stanno i permessi di GitHub e GitLab.
//!
//! Quello del sistema può mancare, per esempio su un server Linux: allora un permesso vale finché Talea resta aperta, e
//! l'utente lo deve sapere.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use keyring::Entry;
use talea_core::{SecretText, ServerAddress, product};
use talea_hosting::Access;

#[derive(Debug, Clone)]
pub enum Vault {
    /// Quello del sistema.
    System,
    /// Uno finto, per le prove automatiche. Le copie lo condividono, come due Talea aperte insieme.
    Memory(Arc<Mutex<HashMap<ServerAddress, SecretText>>>),
    /// Un computer che non ne ha.
    Missing,
}

#[derive(Debug, thiserror::Error)]
#[error("the keychain of this computer cannot be used: {0}")]
struct VaultError(String);

impl Vault {
    /// Un portachiavi che dura quanto la prova.
    pub fn forgetful() -> Self {
        Self::Memory(Arc::default())
    }

    async fn read(&self, server: &ServerAddress) -> Result<Option<SecretText>, VaultError> {
        self.use_entry(server, |entry| match entry.get_secret() {
            Ok(secret) => Ok(String::from_utf8(secret).ok().map(SecretText::new)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error),
        })
        .await
        .unwrap_or_else(|vault| Ok(vault.get(server).cloned()))
    }

    async fn write(&self, server: &ServerAddress, secret: &SecretText) -> Result<(), VaultError> {
        let kept = secret.clone();
        self.use_entry(server, move |entry| {
            entry.set_secret(kept.reveal().as_bytes())
        })
        .await
        .unwrap_or_else(|mut vault| {
            vault.insert(server.clone(), secret.clone());
            Ok(())
        })
    }

    async fn remove(&self, server: &ServerAddress) -> Result<(), VaultError> {
        self.use_entry(server, |entry| match entry.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            removed => removed,
        })
        .await
        .unwrap_or_else(|mut vault| {
            vault.remove(server);
            Ok(())
        })
    }

    /// Lavora con il portachiavi del sistema, o restituisce quello finto. Il primo può rispondere lentamente, o fare una
    /// domanda all'utente: fuori dai thread asincroni.
    async fn use_entry<T: Send + 'static>(
        &self,
        server: &ServerAddress,
        work: impl FnOnce(&Entry) -> keyring::Result<T> + Send + 'static,
    ) -> Result<Result<T, VaultError>, MutexGuard<'_, HashMap<ServerAddress, SecretText>>> {
        match self {
            Self::Memory(vault) => Err(vault.lock().unwrap_or_else(PoisonError::into_inner)),
            Self::Missing => Ok(Err(VaultError("there is none".to_owned()))),
            Self::System => {
                let server = server.to_string();
                let worked = tokio::task::spawn_blocking(move || {
                    Entry::new(product::NAME, &server).and_then(|entry| work(&entry))
                });
                Ok(match worked.await {
                    Ok(done) => done.map_err(|error| VaultError(error.to_string())),
                    Err(error) => Err(VaultError(error.to_string())),
                })
            }
        }
    }
}

/// Permessi dell'utente, uno per server.
#[derive(Debug)]
pub struct Permits {
    vault: Vault,
    /// Quelli che non è stato possibile mettere nel portachiavi.
    loose: Mutex<HashMap<ServerAddress, Access>>,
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
    pub async fn read(&self, server: &ServerAddress) -> Option<Permit> {
        let loose = self.loose().get(server).cloned();
        if let Some(access) = loose {
            return Some(Permit {
                access,
                is_kept: false,
            });
        }
        match self.vault.read(server).await {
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

    pub async fn write(&self, server: &ServerAddress, access: Access) -> Permit {
        let is_kept = match self.vault.write(server, &access.to_secret()).await {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(%error, "an account is only kept in memory");
                false
            }
        };
        let mut loose = self.loose();
        if is_kept {
            loose.remove(server);
        } else {
            loose.insert(server.clone(), access.clone());
        }
        Permit { access, is_kept }
    }

    pub async fn remove(&self, server: &ServerAddress) {
        self.loose().remove(server);
        if let Err(error) = self.vault.remove(server).await {
            tracing::warn!(%error, "an account could not be removed");
        }
    }

    fn loose(&self) -> MutexGuard<'_, HashMap<ServerAddress, Access>> {
        self.loose.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
