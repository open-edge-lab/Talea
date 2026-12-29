//! Account, progetti e richieste di unione su GitHub e GitLab.
//!
//! Chi usa questo crate non sa con quale dei due sta parlando. I dati che arrivano da fuori diventano tipi di dominio
//! qui, e i testi scritti da altri restano testi.

mod access;
mod change_requests;
mod error;
mod github;
mod gitlab;
mod http;
mod moment;
mod page;
mod people;
mod pictures;
mod projects;
mod sign_in;
mod site;
mod talk;
mod texts;
mod writing_requests;

pub use self::access::{Access, renew};
pub use self::change_requests::{ListChangeRequests, ReadChangeRequest};
pub use self::error::HostingError;
pub use self::http::HttpClient;
pub use self::people::{MOST_AUTHORS, ReadAuthors, ReadViewer};
pub use self::pictures::{Pictures, download_picture};
pub use self::projects::ListProjects;
pub use self::sign_in::{SignInAnswer, SignInCode, ask_sign_in_code, await_sign_in};
pub use self::site::HostingSite;
pub use self::talk::{ServiceCall, Talk};
pub use self::writing_requests::{
    CreateChangeRequest, MarkRequestReady, MergeChangeRequest, ReadRequestTarget,
    ReviewChangeRequest,
};
