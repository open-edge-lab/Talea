//! `commands.read`: comandi di git eseguiti su un repository, compresi quelli in corso.
//!
//! Non aspetta il turno: serve proprio a vedere che cosa sta facendo una modifica che dura.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{LoggedCommand, OperationError, RepositoryId, Risk};
use talea_git::RecentCommands;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommandsReadInput {
    pub repository: RepositoryId,
    /// Revisione a cui si era arrivati: ci sono solo i comandi cominciati o finiti dopo. Zero per averli tutti.
    pub after: u64,
}

/// Ultimi comandi eseguiti da Talea, da quando è aperta.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CommandNews {
    /// Da indicare la prossima volta.
    pub revision: u64,
    /// Dal più vecchio. Uno già noto sostituisce quello che si aveva.
    pub commands: Vec<LoggedCommand>,
}

impl Operation for CommandsReadInput {
    const NAME: &'static str = "commands.read";
    const RISK: Risk = Risk::Read;

    type Output = CommandNews;

    async fn run(self, state: &AppState) -> Result<CommandNews, OperationError> {
        let repository = state.repository(&self.repository).await?;
        let log = state.git().await?.command_log();
        let RecentCommands { revision, commands } =
            log.read(repository.layout().root(), self.after);
        Ok(CommandNews { revision, commands })
    }
}
