//! Ciò che GitLab controlla da sé.

use serde::Deserialize;
use talea_core::{Check, CheckState, ChecksState};

use crate::page::Page;

#[derive(Debug, Deserialize)]
pub struct Pipeline {
    pub status: PipelineState,
    pub jobs: Option<Page<Job>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PipelineState {
    Success,
    Failed,
    Canceled,
    Skipped,
    Manual,
    #[serde(other)]
    Running,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    name: Option<String>,
    status: Option<PipelineState>,
    duration: Option<u32>,
    allow_failure: bool,
}

impl PipelineState {
    pub fn of_all(self) -> ChecksState {
        match self {
            Self::Success => ChecksState::Passed,
            Self::Failed | Self::Canceled => ChecksState::Failed,
            Self::Skipped => ChecksState::None,
            // `MANUAL` aspetta che qualcuno faccia partire un passo.
            Self::Manual | Self::Running => ChecksState::Running,
        }
    }
}

impl Job {
    pub fn check(&self) -> Option<Check> {
        let state = match self.status? {
            PipelineState::Success => CheckState::Passed,
            PipelineState::Failed | PipelineState::Canceled if self.allow_failure => {
                CheckState::Skipped
            }
            PipelineState::Failed | PipelineState::Canceled => CheckState::Failed,
            PipelineState::Skipped | PipelineState::Manual => CheckState::Skipped,
            PipelineState::Running => CheckState::Running,
        };
        Some(Check {
            name: self.name.clone()?,
            state,
            seconds: self.duration.filter(|_| state != CheckState::Running),
        })
    }
}
