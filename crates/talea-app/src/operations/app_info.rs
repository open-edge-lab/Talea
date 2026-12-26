//! `app.info`: versione di Talea e stato di git su questo PC.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{ErrorCode, OperationError, Risk, product};
use talea_git::GitVersion;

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
        /// Pericolo noto di questa versione, già corretto in quelle successive.
        danger: Option<GitDanger>,
    },
    Unavailable {
        code: ErrorCode,
        detail: String,
    },
}

/// Che cosa basta fare con un repository malevolo perché possa eseguire codice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GitDanger {
    Opening,
    Cloning,
}

impl GitDanger {
    fn of(version: GitVersion) -> Option<Self> {
        if version.has_unsafe_reading() {
            Some(Self::Opening)
        } else if version.has_unsafe_clone() {
            Some(Self::Cloning)
        } else {
            None
        }
    }
}

impl Operation for AppInfoInput {
    const NAME: &'static str = "app.info";
    const RISK: Risk = Risk::Read;

    type Output = AppInfo;

    async fn run(self, state: &AppState) -> Result<AppInfo, OperationError> {
        let git = match state.git().await {
            Ok(git) => GitInfo::Available {
                version: git.version().to_string(),
                danger: GitDanger::of(git.version()),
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
