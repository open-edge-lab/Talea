//! `project.list`: i progetti di un account collegato, fra cui scegliere che cosa clonare.

use schemars::JsonSchema;
use serde::Deserialize;
use talea_core::{OperationError, ProjectPage, Risk, ServerAddress};
use talea_hosting::ListProjects;

use crate::operation::Operation;
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectListInput {
    pub server: ServerAddress,
    /// `next` della parte precedente. Manca per la prima.
    pub after: Option<String>,
}

impl Operation for ProjectListInput {
    const NAME: &'static str = "project.list";
    const RISK: Risk = Risk::Read;

    type Output = ProjectPage;

    async fn run(self, state: &AppState) -> Result<ProjectPage, OperationError> {
        let listing = ListProjects { after: self.after };
        state.accounts().call(&self.server, &listing).await
    }
}
