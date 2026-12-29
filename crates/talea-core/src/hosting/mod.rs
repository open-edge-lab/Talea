//! I servizi che ospitano i progetti di un team, come GitHub e GitLab, e chi ci lavora.

mod change_request;
mod new_request;
mod project;
mod project_path;
mod server_address;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use self::change_request::{
    ChangeRequest, ChangeRequestList, ChangeRequestSummary, Check, CheckState, ChecksState,
    MergeObstacle, MergeWay, Opinion, RequestSource, RequestState, Review, Reviewer,
};
pub use self::new_request::{CreatedRequest, RequestTarget, Verdict};
pub use self::project::{Project, ProjectPage, ProjectPlace};
pub use self::project_path::{InvalidProjectPath, ProjectPath};
pub use self::server_address::{InvalidServerAddress, ServerAddress};

/// Di che servizio si tratta. Lo stesso programma può girare su più server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum HostingService {
    #[serde(rename = "github")]
    GitHub,
    #[serde(rename = "gitlab")]
    GitLab,
}

/// Una persona, per come la conosce un servizio. Nome e identificativo li sceglie lei: sono testo da mostrare.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Person {
    pub login: String,
    /// Manca se non l'ha scritto.
    pub name: Option<String>,
    /// Manca se non ne ha una, o se sta su un server che non è del servizio.
    pub picture: Option<PictureId>,
}

/// Immagine di una persona. È un'impronta, non un indirizzo: chi la chiede non sceglie da dove scaricarla.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct PictureId(pub String);

/// Account con cui l'utente si è fatto riconoscere da un server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConnectedAccount {
    pub service: HostingService,
    pub server: ServerAddress,
    pub person: Person,
    pub state: AccountState,
}

/// Se un account collegato si può usare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccountState {
    Valid,
    /// Vale finché Talea resta aperta: questo computer non ha un portachiavi in cui conservarlo.
    UntilClosed,
    /// Il server non lo accetta più: bisogna collegarlo di nuovo.
    NotAccepted,
}
