//! Richieste di unire un branch: "pull request" su GitHub, "merge request" su GitLab.
//!
//! Titoli, descrizioni e nomi li può scrivere chiunque: sono testo da mostrare, mai da interpretare.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Person, ProjectPath};
use crate::commit_id::CommitId;
use crate::reference_name::ReferenceName;

/// Una richiesta aperta, per un elenco.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequestSummary {
    /// Con cui la si riconosce nel suo progetto, come 12 in `#12`.
    pub number: u32,
    pub title: String,
    /// Manca se il suo account non c'è più.
    pub author: Option<Person>,
    /// Secondi dal 1970.
    pub created_at: Option<i64>,
    /// Branch da unire, e dove si trova.
    pub branch: ReferenceName,
    pub source: RequestSource,
    /// Branch in cui unirlo.
    pub into: ReferenceName,
    /// Ultimo commit del branch da unire.
    pub head: CommitId,
    pub is_draft: bool,
    pub checks: ChecksState,
    /// Vero se qualcuno ha chiesto una revisione a chi guarda, e non l'ha ancora data.
    pub is_waiting_for_me: bool,
}

/// Da che progetto arriva una richiesta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum RequestSource {
    /// Lo stesso in cui va unita.
    SameProject,
    /// La copia di qualcun altro.
    Fork { project: ProjectPath },
    /// Una copia che non c'è più, o che non si può vedere. I suoi commit ci sono ancora.
    Unknown,
}

/// Com'è andato, tutto insieme, ciò che il servizio controlla da sé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChecksState {
    /// Il progetto non ne ha.
    None,
    Running,
    Passed,
    Failed,
}

/// Le richieste aperte di un progetto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ChangeRequestList {
    /// Dall'ultima in cui è successo qualcosa.
    pub requests: Vec<ChangeRequestSummary>,
    /// Quante ce ne sono: possono essere più di quelle elencate.
    pub total: u32,
    /// Branch in cui di solito si uniscono. Manca se il progetto è vuoto.
    pub usual: Option<ReferenceName>,
    /// Progetto da cui nasce, se è un fork: di solito le richieste si aprono là.
    pub parent: Option<ProjectPath>,
}

/// Tutto ciò che si mostra di una richiesta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequest {
    pub summary: ChangeRequestSummary,
    pub state: RequestState,
    /// Commit del branch in cui va unita con cui confrontarla: ciò che porta comincia dall'ultimo in comune.
    pub base: CommitId,
    pub body: String,
    /// Vero se l'ha aperta chi guarda.
    pub is_own: bool,
    pub checks: Vec<Check>,
    pub reviews: Vec<Review>,
    pub comments: u32,
    /// Modi in cui chi guarda può unirla, dal consueto. Nessuno, se non ha il permesso.
    pub merge_ways: Vec<MergeWay>,
    /// Perché adesso il servizio non la unirebbe, per quanto se ne sa.
    pub obstacle: Option<MergeObstacle>,
    /// Vero se di solito il progetto elimina il branch dopo averlo unito.
    pub deletes_branch: bool,
}

/// Che fine ha fatto una richiesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RequestState {
    Open,
    Merged,
    /// Chiusa senza unirla.
    Closed,
}

/// Un controllo: la compilazione, le prove, …
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Check {
    pub name: String,
    pub state: CheckState,
    /// Quanto è durato, se è finito.
    pub seconds: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Running,
    Passed,
    Failed,
    /// Non serviva, o non è bloccante.
    Skipped,
}

/// Che cosa pensa qualcuno di una richiesta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub reviewer: Reviewer,
    pub opinion: Opinion,
    /// Vuoto se non ha scritto nulla.
    pub text: String,
    /// Vero se è di chi guarda.
    pub is_own: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reviewer {
    Person {
        person: Person,
    },
    /// Un gruppo intero: basta che risponda uno.
    Team {
        name: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Opinion {
    /// Non ha ancora risposto.
    Awaited,
    Approved,
    ChangesRequested,
    /// Ha scritto qualcosa, senza dire né sì né no.
    Commented,
}

/// Come unire una richiesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MergeWay {
    /// Come vuole il progetto, che lo decide per tutti.
    Usual,
    /// Con un commit di unione.
    Merge,
    /// In un solo commit.
    Squash,
    /// I commit uno dopo l'altro, senza unione.
    Rebase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MergeObstacle {
    Draft,
    Conflicts,
    ChecksFailed,
    ChecksRunning,
    ReviewMissing,
    ChangesRequested,
    /// Ci sono discussioni ancora aperte.
    DiscussionsOpen,
    /// Prima deve ricevere ciò che è arrivato nel frattempo nell'altro branch.
    Outdated,
    /// Il servizio ci sta ancora pensando.
    Undecided,
    /// Una regola del progetto, che qui non si conosce.
    OtherRule,
}
