//! `change_request.list`: le richieste di unione aperte nel progetto a cui porta un repository.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talea_core::{
    ChangeRequestList, ChangeRequestSummary, HostingService, OperationError, ProjectPlace,
    ReferenceName, RepositoryId, Risk, ServerAddress,
};
use talea_hosting::ListChangeRequests;

use crate::operation::Operation;
use crate::requests::{HostedProject, HostedProjects};
use crate::state::AppState;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeRequestListInput {
    pub repository: RepositoryId,
    /// Uno dei progetti proposti. Se manca è quello in cui di solito si aprono.
    pub place: Option<ProjectPlace>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OpenRequests {
    /// Nessun remoto porta a un servizio che Talea conosce.
    NoService,
    /// Per chiederle serve un account.
    NoAccount {
        service: HostingService,
        server: ServerAddress,
    },
    Found {
        /// Progetti fra cui scegliere: quelli dei remoti, e quello da cui nasce un fork.
        projects: Vec<HostedProject>,
        /// Quello di cui sono le richieste.
        current: HostedProject,
        /// Branch in cui di solito si uniscono. Manca se il progetto è vuoto.
        usual: Option<ReferenceName>,
        /// Dall'ultima in cui è successo qualcosa.
        requests: Vec<ListedRequest>,
        /// Quante ce ne sono: possono essere più di quelle elencate.
        total: u32,
    },
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListedRequest {
    pub request: ChangeRequestSummary,
    /// Branch locale in cui la si prova. Può non esserci ancora.
    pub local_branch: ReferenceName,
}

impl Operation for ChangeRequestListInput {
    const NAME: &'static str = "change_request.list";
    const RISK: Risk = Risk::Read;

    type Output = OpenRequests;

    async fn run(self, state: &AppState) -> Result<OpenRequests, OperationError> {
        let projects = HostedProjects::read(state, &self.repository).await?;
        let chosen = match &self.place {
            Some(place) => {
                let site = state.accounts().site(&place.server).await?;
                projects.at(site.service, place)
            }
            None => match projects.known.first() {
                Some(first) => first.clone(),
                None => return Ok(without_projects(projects)),
            },
        };
        let mut list = list(state, &chosen).await?;
        let mut choices = projects.known.clone();
        let mut current = chosen;
        let parent = list.parent.take().map(|project| {
            let server = current.place.server.clone();
            projects.at(current.service, &ProjectPlace { server, project })
        });
        if let Some(parent) = parent {
            // Chi ha un fork di solito propone le sue modifiche al progetto da cui nasce.
            if self.place.is_none() && !HostedProjects::is_source(&current) {
                match self::list(state, &parent).await {
                    Ok(theirs) => (list, current) = (theirs, parent.clone()),
                    Err(error) => tracing::info!(%error, "the source of a fork cannot be read"),
                }
            }
            add(&mut choices, parent);
        }
        add(&mut choices, current.clone());
        let mut requests = Vec::new();
        for request in list.requests {
            let trial = projects.trial_branch(&current, &request).await?;
            requests.push(ListedRequest {
                local_branch: trial.name,
                request,
            });
        }
        Ok(OpenRequests::Found {
            requests,
            usual: list.usual,
            total: list.total,
            projects: choices,
            current,
        })
    }
}

fn without_projects(projects: HostedProjects) -> OpenRequests {
    match projects.without_account {
        Some(site) => OpenRequests::NoAccount {
            service: site.service,
            server: site.server,
        },
        None => OpenRequests::NoService,
    }
}

async fn list(
    state: &AppState,
    hosted: &HostedProject,
) -> Result<ChangeRequestList, OperationError> {
    let ProjectPlace { server, project } = hosted.place.clone();
    let listing = ListChangeRequests { project };
    state.accounts().call(&server, &listing).await
}

fn add(choices: &mut Vec<HostedProject>, project: HostedProject) {
    if !choices.contains(&project) {
        choices.push(project);
    }
}
