//! Ciò che si fa a una merge request.

use hyper::Method;
use serde::Deserialize;
use serde_json::{Value, json};
use talea_core::{CreatedRequest, MergeWay, ProjectPath, Verdict};

use super::{Viewer, missing, read};
use crate::error::{HostingError, brief};
use crate::http::encoded;
use crate::talk::Talk;
use crate::writing_requests::{
    CreateChangeRequest, MergeChangeRequest, ReviewChangeRequest, check_place, explain_refusal,
};

pub async fn create(
    talk: Talk<'_>,
    new: &CreateChangeRequest,
) -> Result<CreatedRequest, HostingError> {
    #[derive(Deserialize)]
    struct Created {
        iid: u32,
    }
    let title = if new.is_draft {
        format!("Draft: {}", new.title)
    } else {
        new.title.clone()
    };
    let mut content = json!({
        "source_branch": new.branch,
        "target_branch": new.into,
        "title": title,
        "description": new.body,
    });
    if new.is_from_fork() {
        content["target_project_id"] = json!(read_id(talk, &new.target).await?);
    }
    let place = format!("projects/{}/merge_requests", encoded(new.source.as_str()));
    let answer = talk.write(Method::POST, &place, &content).await?;
    let Created { iid: number } = answer.read()?;
    let mut are_reviewers_asked = true;
    if !new.reviewers.is_empty()
        && let Err(error) = add_reviewers(talk, &new.target, number, &new.reviewers).await
    {
        tracing::warn!(%error, "the reviewers were not asked");
        are_reviewers_asked = false;
    }
    Ok(CreatedRequest {
        number,
        are_reviewers_asked,
    })
}

/// Numero con cui GitLab riconosce un progetto.
async fn read_id(talk: Talk<'_>, project: &ProjectPath) -> Result<u64, HostingError> {
    #[derive(Deserialize)]
    struct Data {
        project: Option<Known>,
    }
    #[derive(Deserialize)]
    struct Known {
        /// Come `gid://gitlab/Project/42`.
        id: String,
    }
    let query = include_str!("../project_id.graphql");
    let data: Data = talk.ask(query, json!({ "project": project })).await?;
    let known = data.project.ok_or_else(|| missing(project))?;
    let number = known.id.rsplit('/').next().and_then(|id| id.parse().ok());
    number.ok_or_else(|| HostingError::InvalidAnswer {
        server: talk.site.server.host().to_owned(),
        reason: format!("{:?} is not the identifier of a project", known.id),
    })
}

/// Una modifica in GraphQL. Il motivo per cui non è riuscita sta nella risposta.
async fn change(talk: Talk<'_>, mutation: &str, variables: Value) -> Result<(), HostingError> {
    let data: Value = talk.ask(mutation, variables).await?;
    let outcomes = data.as_object().into_iter().flat_map(|data| data.values());
    let errors = outcomes.filter_map(|outcome| outcome["errors"].as_array());
    let errors: Vec<_> = errors.flatten().filter_map(Value::as_str).collect();
    if errors.is_empty() {
        return Ok(());
    }
    Err(HostingError::Refused {
        status: hyper::StatusCode::OK,
        reason: brief(&errors.join("\n")),
    })
}

async fn add_reviewers(
    talk: Talk<'_>,
    project: &ProjectPath,
    number: u32,
    people: &[String],
) -> Result<(), HostingError> {
    let mutation = include_str!("../set_reviewers.graphql");
    let number = number.to_string();
    let variables = json!({ "project": project, "number": number, "people": people });
    change(talk, mutation, variables).await
}

fn place_of(project: &ProjectPath, number: u32) -> String {
    let project = encoded(project.as_str());
    format!("projects/{project}/merge_requests/{number}")
}

/// Anche a chi non ha il permesso GitLab risponde come se il token non valesse più. Qui il token ha appena
/// funzionato: a mancare è il permesso.
fn explain(error: HostingError) -> HostingError {
    match explain_refusal(error) {
        HostingError::AccountNotAccepted { .. } => HostingError::NotAllowed {
            reason: "this account has no permission to do it".to_owned(),
        },
        error => error,
    }
}

pub async fn review(talk: Talk<'_>, review: &ReviewChangeRequest) -> Result<(), HostingError> {
    let ReviewChangeRequest {
        project,
        number,
        head,
        into,
        verdict,
        text,
    } = review;
    let place = place_of(project, *number);
    // Serve anche a sapere che il token vale ancora.
    let known = read(talk, project, *number).await?;
    if *verdict == Verdict::Approve {
        check_place(&known, into)?;
        let content = json!({ "sha": head });
        let approve = format!("{place}/approve");
        let approved = talk.write(Method::POST, &approve, &content).await;
        approved.map_err(explain)?;
    }
    if !text.is_empty() {
        let content = json!({ "body": text });
        let notes = format!("{place}/notes");
        let written = talk.write(Method::POST, &notes, &content).await;
        written.map_err(explain)?;
    }
    if *verdict == Verdict::RequestChanges
        && let Err(error) = request_changes(talk, project, *number).await
    {
        // Ciò che va cambiato è già scritto: manca solo il segno accanto al nome.
        tracing::warn!(%error, "the comment is there, but it does not ask for changes");
    }
    Ok(())
}

/// Lo può fare solo chi è fra i revisori.
async fn request_changes(
    talk: Talk<'_>,
    project: &ProjectPath,
    number: u32,
) -> Result<(), HostingError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Data {
        current_user: Option<Viewer>,
    }
    let ask = async || {
        let variables = json!({ "project": project, "number": number.to_string() });
        change(talk, include_str!("../request_changes.graphql"), variables).await
    };
    if ask().await.is_ok() {
        return Ok(());
    }
    let query = include_str!("../viewer.graphql");
    let data: Data = talk.ask(query, json!({})).await?;
    let viewer = data.current_user.map(|viewer| viewer.username);
    let viewer: Vec<String> = viewer.into_iter().collect();
    add_reviewers(talk, project, number, &viewer).await?;
    ask().await
}

pub async fn mark_ready(
    talk: Talk<'_>,
    project: &ProjectPath,
    number: u32,
) -> Result<(), HostingError> {
    let variables = json!({ "project": project, "number": number.to_string() });
    change(talk, include_str!("../mark_ready.graphql"), variables).await
}

pub async fn merge(talk: Talk<'_>, merge: &MergeChangeRequest) -> Result<(), HostingError> {
    let MergeChangeRequest {
        project,
        number,
        head,
        into,
        way,
    } = merge;
    let known = read(talk, project, *number).await?;
    check_place(&known, into)?;
    if known.merge_ways.is_empty() {
        let reason = "this account cannot merge here".to_owned();
        return Err(HostingError::NotAllowed { reason });
    }
    let content = json!({
        "sha": head,
        "squash": *way == MergeWay::Squash,
        // Eliminare il branch è un'altra operazione, che prima guarda che cosa contiene.
        "should_remove_source_branch": false,
    });
    let place = format!("{}/merge", place_of(project, *number));
    let merged = talk.write(Method::PUT, &place, &content).await;
    merged.map_err(explain)?;
    Ok(())
}
