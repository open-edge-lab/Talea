//! Aprire, rivedere e unire una richiesta.
//!
//! Se il permesso dell'account scade a metà tutto si ripete da capo: ciò che può essere già successo non deve
//! fallire.

use talea_core::{
    ChangeRequest, CommitId, CreatedRequest, HostingService, MergeWay, ProjectPath, ReferenceName,
    RequestTarget, Verdict,
};

use crate::error::HostingError;
use crate::talk::{ServiceCall, Talk};
use crate::texts::Shorten;
use crate::{github, gitlab};

/// Ciò che serve sapere di un progetto per aprirci una richiesta.
#[derive(Debug, Clone)]
pub struct ReadRequestTarget {
    pub project: ProjectPath,
}

impl ServiceCall for ReadRequestTarget {
    type Answer = RequestTarget;

    async fn make(&self, talk: Talk<'_>) -> Result<RequestTarget, HostingError> {
        let read = match talk.site.service {
            HostingService::GitHub => github::change_requests::read_target(talk, self).await,
            HostingService::GitLab => gitlab::change_requests::read_target(talk, self).await,
        };
        let mut target = read?;
        target.shorten();
        Ok(target)
    }
}

/// Apre una richiesta. I commit devono già essere nel servizio.
#[derive(Debug, Clone)]
pub struct CreateChangeRequest {
    /// Progetto in cui aprirla.
    pub target: ProjectPath,
    /// Progetto con il branch da unire. È lo stesso, se non arriva da un fork.
    pub source: ProjectPath,
    pub branch: ReferenceName,
    pub into: ReferenceName,
    pub title: String,
    pub body: String,
    pub is_draft: bool,
    /// Account a cui chiedere una revisione.
    pub reviewers: Vec<String>,
}

impl CreateChangeRequest {
    pub(crate) fn is_from_fork(&self) -> bool {
        !self.source.is_same_as(self.target.as_str())
    }
}

impl ServiceCall for CreateChangeRequest {
    type Answer = CreatedRequest;

    async fn make(&self, talk: Talk<'_>) -> Result<CreatedRequest, HostingError> {
        match talk.site.service {
            HostingService::GitHub => github::change_requests::create(talk, self).await,
            HostingService::GitLab => gitlab::change_requests::create(talk, self).await,
        }
    }
}

/// Dice che cosa si pensa di una richiesta.
#[derive(Debug, Clone)]
pub struct ReviewChangeRequest {
    pub project: ProjectPath,
    pub number: u32,
    /// Ultimo commit guardato: ciò che arriva dopo non è stato rivisto.
    pub head: CommitId,
    /// Branch in cui va, per quanto ne sa l'utente: ciò che va bene in uno può non andare in un altro.
    pub into: ReferenceName,
    pub verdict: Verdict,
    /// Può essere vuoto solo approvando.
    pub text: String,
}

impl ServiceCall for ReviewChangeRequest {
    type Answer = ();

    async fn make(&self, talk: Talk<'_>) -> Result<(), HostingError> {
        match talk.site.service {
            HostingService::GitHub => github::change_requests::review(talk, self).await,
            HostingService::GitLab => gitlab::change_requests::review(talk, self).await,
        }
    }
}

/// Dice che una bozza è pronta da rivedere.
#[derive(Debug, Clone)]
pub struct MarkRequestReady {
    pub project: ProjectPath,
    pub number: u32,
}

impl ServiceCall for MarkRequestReady {
    type Answer = ();

    async fn make(&self, talk: Talk<'_>) -> Result<(), HostingError> {
        let Self { project, number } = self;
        match talk.site.service {
            HostingService::GitHub => {
                github::change_requests::mark_ready(talk, project, *number).await
            }
            HostingService::GitLab => {
                gitlab::change_requests::mark_ready(talk, project, *number).await
            }
        }
    }
}

/// Unisce una richiesta, se l'ultimo commit e il branch in cui va sono quelli che l'utente ha visto. Il suo branch
/// resta.
#[derive(Debug, Clone)]
pub struct MergeChangeRequest {
    pub project: ProjectPath,
    pub number: u32,
    pub head: CommitId,
    pub into: ReferenceName,
    pub way: MergeWay,
}

impl ServiceCall for MergeChangeRequest {
    type Answer = ();

    async fn make(&self, talk: Talk<'_>) -> Result<(), HostingError> {
        match talk.site.service {
            HostingService::GitHub => github::change_requests::merge(talk, self).await,
            HostingService::GitLab => gitlab::change_requests::merge(talk, self).await,
        }
    }
}

/// Chi ha aperto una richiesta può mandarla in un altro branch senza cambiarne i commit, e il servizio la unirebbe lì.
pub(crate) fn check_place(known: &ChangeRequest, into: &ReferenceName) -> Result<(), HostingError> {
    if known.summary.into == *into {
        return Ok(());
    }
    let reason = format!("it now goes into {}", known.summary.into);
    Err(HostingError::Changed { reason })
}

pub(crate) fn check_commit(known: &ChangeRequest, head: CommitId) -> Result<(), HostingError> {
    if known.summary.head == head {
        return Ok(());
    }
    let reason = format!("its last commit is now {}", known.summary.head);
    Err(HostingError::Changed { reason })
}

/// Un servizio risponde così se l'ultimo commit non è quello indicato, o se una regola non permette di unire.
pub(crate) fn explain_refusal(error: HostingError) -> HostingError {
    use hyper::StatusCode;
    match error {
        HostingError::Refused {
            status: StatusCode::CONFLICT,
            reason,
        } => HostingError::Changed { reason },
        HostingError::Refused {
            status: StatusCode::METHOD_NOT_ALLOWED,
            reason,
        } => HostingError::NotMergeable { reason },
        error => error,
    }
}
