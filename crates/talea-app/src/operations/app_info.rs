//! `app.info`: versione di Talea e stato di git su questo PC.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{ErrorCode, OperationError, Risk, product};

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AppInfoInput {}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub git: GitInfo,
}

/// Un git assente non impedisce a Talea di avviarsi: l'interfaccia spiega come rimediare.
#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum GitInfo {
    Available {
        version: String,
        /// Vero se clonare un repository malevolo può eseguire codice.
        has_unsafe_clone: bool,
    },
    Unavailable {
        code: ErrorCode,
        detail: String,
    },
}

impl Operation for AppInfoInput {
    const NAME: &'static str = "app.info";
    const RISK: Risk = Risk::Read;

    type Output = AppInfo;

    async fn run(self, state: &AppState) -> Result<AppInfo, OperationError> {
        let git = match state.git().await {
            Ok(git) => GitInfo::Available {
                version: git.version().to_string(),
                has_unsafe_clone: git.version().has_unsafe_clone(),
            },
            Err(OperationError { code, detail }) => GitInfo::Unavailable { code, detail },
        };
        Ok(AppInfo {
            name: product::NAME,
            version: product::VERSION,
            git,
        })
    }
}
