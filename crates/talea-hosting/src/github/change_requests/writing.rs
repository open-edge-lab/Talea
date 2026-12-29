//! Ciò che si fa a una pull request. In REST, che non chiede prima gli identificativi interni di GitHub.

use hyper::Method;
use serde::Deserialize;
use serde_json::{Value, json};
use talea_core::{CreatedRequest, MergeWay, ProjectPath, Verdict};

use super::{missing, read};
use crate::error::HostingError;
use crate::talk::Talk;
use crate::writing_requests::{
    CreateChangeRequest, MergeChangeRequest, ReviewChangeRequest, check_commit, check_place,
    explain_refusal,
};

pub async fn create(
    talk: Talk<'_>,
    new: &CreateChangeRequest,
) -> Result<CreatedRequest, HostingError> {
    #[derive(Deserialize)]
    struct Created {
        number: u32,
    }
    let CreateChangeRequest { target, source, .. } = new;
    let head = if new.is_from_fork() {
        format!("{}:{}", source.owner(), new.branch)
    } else {
        new.branch.to_string()
    };
    let mut content = json!({
        "title": new.title,
        "head": head,
        "base": new.into,
        "body": new.body,
        "draft": new.is_draft,
    });
    if new.is_from_fork() && source.owner().eq_ignore_ascii_case(target.owner()) {
        // Chi lo possiede non basta a riconoscerlo: serve anche il nome.
        content["head_repo"] = json!(source.name());
    }
    let place = format!("repos/{target}/pulls");
    let answer = talk.write(Method::POST, &place, &content).await?;
    let Created { number } = answer.read()?;
    let mut are_reviewers_asked = true;
    if !new.reviewers.is_empty() {
        let place = format!("{place}/{number}/requested_reviewers");
        let content = json!({ "reviewers": new.reviewers });
        if let Err(error) = talk.write(Method::POST, &place, &content).await {
            tracing::warn!(%error, "the reviewers were not asked");
            are_reviewers_asked = false;
        }
    }
    Ok(CreatedRequest {
        number,
        are_reviewers_asked,
    })
}

pub async fn review(talk: Talk<'_>, review: &ReviewChangeRequest) -> Result<(), HostingError> {
    let ReviewChangeRequest {
        project, number, ..
    } = review;
    if review.verdict == Verdict::Approve {
        // GitHub accetta un parere su qualsiasi commit della richiesta, e poi lo mostra come se valesse per tutta.
        let known = read(talk, project, *number).await?;
        check_commit(&known, review.head)?;
        check_place(&known, &review.into)?;
    }
    let event = match review.verdict {
        Verdict::Approve => "APPROVE",
        Verdict::RequestChanges => "REQUEST_CHANGES",
        Verdict::Comment => "COMMENT",
    };
    let content = json!({ "commit_id": review.head, "event": event, "body": review.text });
    let place = format!("repos/{project}/pulls/{number}/reviews");
    talk.write(Method::POST, &place, &content).await?;
    Ok(())
}

/// In REST non c'è.
pub async fn mark_ready(
    talk: Talk<'_>,
    project: &ProjectPath,
    number: u32,
) -> Result<(), HostingError> {
    #[derive(Deserialize)]
    struct Data {
        repository: Option<Repository>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Repository {
        pull_request: Option<Known>,
    }
    #[derive(Deserialize)]
    struct Known {
        id: String,
    }
    let variables = json!({ "owner": project.owner(), "name": project.name(), "number": number });
    let query = include_str!("../request_id.graphql");
    let Data { repository } = talk.ask(query, variables).await?;
    let known = repository.and_then(|repository| repository.pull_request);
    let Known { id } = known.ok_or_else(|| missing(project))?;
    let mutation = include_str!("../mark_ready.graphql");
    talk.ask::<Value>(mutation, json!({ "request": id }))
        .await?;
    Ok(())
}

pub async fn merge(talk: Talk<'_>, merge: &MergeChangeRequest) -> Result<(), HostingError> {
    let MergeChangeRequest {
        project, number, ..
    } = merge;
    check_place(&read(talk, project, *number).await?, &merge.into)?;
    let method = match merge.way {
        MergeWay::Usual | MergeWay::Merge => "merge",
        MergeWay::Squash => "squash",
        MergeWay::Rebase => "rebase",
    };
    let content = json!({ "sha": merge.head, "merge_method": method });
    let place = format!("repos/{project}/pulls/{number}/merge");
    let merged = talk.write(Method::PUT, &place, &content).await;
    merged.map_err(explain_refusal)?;
    Ok(())
}
