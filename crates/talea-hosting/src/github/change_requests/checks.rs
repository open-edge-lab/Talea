//! Ciò che GitHub controlla da sé: le Actions, e i programmi che ci scrivono il loro esito.

use serde::Deserialize;
use talea_core::{Check, CheckState, ChecksState};

use crate::moment::seconds;
use crate::page::Page;

#[derive(Debug, Deserialize)]
pub struct Committed {
    pub commit: Checked,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    /// Manca se il progetto non ha controlli.
    pub status_check_rollup: Option<Rollup>,
}

#[derive(Debug, Deserialize)]
pub struct Rollup {
    state: StatusState,
    pub contexts: Option<Page<Context>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StatusState {
    Success,
    Failure,
    Error,
    Pending,
    Expected,
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "__typename")]
pub enum Context {
    #[serde(rename = "CheckRun", rename_all = "camelCase")]
    Run {
        name: String,
        /// Manca finché non è finito.
        conclusion: Option<Conclusion>,
        started_at: Option<String>,
        completed_at: Option<String>,
    },
    /// Lo scrive un programma che non usa i controlli di GitHub.
    #[serde(rename = "StatusContext")]
    Status { context: String, state: StatusState },
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Conclusion {
    Success,
    Neutral,
    Skipped,
    Stale,
    /// Tutti gli altri vogliono dire che qualcosa non va.
    #[serde(other)]
    Failure,
}

impl Rollup {
    pub fn state(&self) -> ChecksState {
        match self.state {
            StatusState::Success => ChecksState::Passed,
            StatusState::Failure | StatusState::Error => ChecksState::Failed,
            StatusState::Pending | StatusState::Expected | StatusState::Other => {
                ChecksState::Running
            }
        }
    }
}

impl Context {
    pub fn check(&self) -> Option<Check> {
        match self {
            Self::Run {
                name,
                conclusion,
                started_at,
                completed_at,
            } => Some(Check {
                name: name.clone(),
                state: match conclusion {
                    None => CheckState::Running,
                    Some(Conclusion::Success) => CheckState::Passed,
                    Some(Conclusion::Neutral | Conclusion::Skipped | Conclusion::Stale) => {
                        CheckState::Skipped
                    }
                    Some(Conclusion::Failure) => CheckState::Failed,
                },
                seconds: started_at
                    .as_deref()
                    .and_then(seconds)
                    .zip(completed_at.as_deref().and_then(seconds))
                    .and_then(|(start, end)| u32::try_from(end - start).ok()),
            }),
            Self::Status { context, state } => Some(Check {
                name: context.clone(),
                state: match state {
                    StatusState::Success => CheckState::Passed,
                    StatusState::Failure | StatusState::Error => CheckState::Failed,
                    StatusState::Pending | StatusState::Expected | StatusState::Other => {
                        CheckState::Running
                    }
                },
                seconds: None,
            }),
            Self::Other => None,
        }
    }
}
