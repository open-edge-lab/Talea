//! Aprire una richiesta di unione, e dire che cosa se ne pensa.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Person;
use crate::reference_name::ReferenceName;

/// Ciò che serve sapere di un progetto per aprirci una richiesta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RequestTarget {
    /// Branch in cui di solito si uniscono. Manca se il progetto è vuoto.
    pub usual: Option<ReferenceName>,
    /// Possono essercene altri.
    pub branches: Vec<ReferenceName>,
    /// A chi si può chiedere una revisione. Nessuno, se chi guarda non può chiederla.
    pub reviewers: Vec<Person>,
}

/// Una richiesta appena aperta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatedRequest {
    pub number: u32,
    /// Falso se il servizio non ha voluto chiedere la revisione a tutti: la richiesta c'è comunque.
    pub are_reviewers_asked: bool,
}

/// Che cosa dice chi rivede una richiesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Approve,
    RequestChanges,
    /// Né sì né no.
    Comment,
}
