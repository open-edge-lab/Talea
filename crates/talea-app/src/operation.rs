//! Contratto comune a ogni funzione del prodotto.

use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use talea_core::{OperationError, Risk};

use crate::state::AppState;

/// Una funzione di Talea: il tipo che la implementa è anche il suo input.
///
/// Per convenzione l'operazione `repo.open` è implementata da `RepoOpenInput`, nel file
/// `operations/repo_open.rs`.
pub trait Operation: DeserializeOwned + JsonSchema + Send + 'static {
    /// Nome stabile, usato dalle interfacce per chiamarla.
    const NAME: &'static str;
    /// Decide conferme e permessi. Una variante più rischiosa è un'altra operazione.
    const RISK: Risk;

    type Output: Serialize + JsonSchema + Send + 'static;

    fn run(
        self,
        state: &AppState,
    ) -> impl Future<Output = Result<Self::Output, OperationError>> + Send;
}

/// Riceve, una per una, tutte le operazioni disponibili.
///
/// Serve a chi deve conoscerne i tipi: il registro, la generazione dei tipi TypeScript e, in
/// seguito, gli strumenti per gli LLM.
pub trait OperationVisitor {
    fn visit<O: Operation>(&mut self);
}
