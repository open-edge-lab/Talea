//! Account, progetti e richieste di unione su GitHub e GitLab.
//!
//! Chi usa questo crate non sa con quale dei due sta parlando. I dati che arrivano da fuori diventano tipi di dominio
//! qui, e i testi scritti da altri restano testi.

mod access;
mod error;
mod github;
mod gitlab;
mod http;
mod people;
mod pictures;
mod sign_in;
mod site;
mod talk;

pub use self::access::{Access, renew};
pub use self::error::HostingError;
pub use self::http::HttpClient;
pub use self::people::read_viewer;
pub use self::pictures::Pictures;
pub use self::sign_in::{SignInAnswer, SignInCode, ask_sign_in_code, await_sign_in};
pub use self::site::HostingSite;
pub use self::talk::Talk;
