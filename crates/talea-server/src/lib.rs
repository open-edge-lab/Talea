//! Servizio HTTPS locale che offre Talea al browser.
//!
//! Ascolta solo sul PC su cui gira. Ogni richiesta passa dai controlli di [`guard`] e, tranne
//! l'accesso, richiede un token di sessione.

mod assets;
mod certificate;
mod guard;
mod login_codes;
mod response;
mod routes;
mod secret;
mod service;
mod sessions;
mod trust;

pub use certificate::{CertificateError, LocalCertificate};
pub use login_codes::LoginCodes;
pub use service::{Service, ServiceError};
pub use trust::{TrustError, TrustStore};
