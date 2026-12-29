//! Conversazione con un servizio per conto di un account.

use hyper::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use talea_core::SecretText;

use crate::error::{HostingError, brief};
use crate::http::{Answer, HttpClient, Question};
use crate::pictures::Pictures;
use crate::site::HostingSite;

/// Chi parla, con quale servizio, e con quale permesso.
#[derive(Debug, Clone, Copy)]
pub struct Talk<'a> {
    pub http: &'a HttpClient,
    pub site: &'a HostingSite,
    pub token: &'a SecretText,
    pub pictures: &'a Pictures,
}

/// Ciò che si può chiedere a un servizio per conto di un account.
///
/// È un valore, e non una funzione, perché chi la fa possa ripeterla con un altro permesso se il primo è scaduto.
pub trait ServiceCall {
    type Answer: Send;

    fn make(
        &self,
        talk: Talk<'_>,
    ) -> impl Future<Output = Result<Self::Answer, HostingError>> + Send;
}

impl Talk<'_> {
    /// Una domanda in GraphQL: `query` ha un nome, che i server di prova riconoscono.
    pub(crate) async fn ask<T: DeserializeOwned>(
        &self,
        query: &str,
        variables: Value,
    ) -> Result<T, HostingError> {
        let content = json!({ "query": query, "variables": variables });
        let question = Question::new(Method::POST, self.site.questions()).about(&content);
        let answer = self.send(question).await?;
        let mut content = answer.json()?;
        let data = content["data"].take();
        if let Some(error) = content["errors"].get(0) {
            // Con una risposta parziale mancano solo dei dettagli: di un progetto che l'account non può vedere, per
            // esempio. Se non c'è niente, il motivo è questo.
            let is_empty = data
                .as_object()
                .is_none_or(|data| data.values().all(Value::is_null));
            if is_empty {
                return Err(failure_in(error));
            }
            tracing::debug!(%error, "a part of the answer is missing");
        }
        serde_json::from_value(data).map_err(|error| answer.invalid(error))
    }

    /// Una richiesta in REST, per ciò che in GraphQL non c'è. `path` viene dopo l'indirizzo comune a tutte.
    pub(crate) async fn write(
        &self,
        method: Method,
        path: &str,
        content: &Value,
    ) -> Result<Answer, HostingError> {
        let address = format!("{}/{path}", self.site.rest());
        self.send(Question::new(method, address).about(content))
            .await
    }

    /// Manda una domanda con il permesso dell'account, e capisce perché viene rifiutata.
    pub(crate) async fn send(&self, question: Question) -> Result<Answer, HostingError> {
        let server = || self.site.server.host().to_owned();
        let Some(question) = question.signed(self.token) else {
            return Err(HostingError::AccountNotAccepted { server: server() });
        };
        let answer = self.http.ask(question).await?;
        let status = answer.status;
        if status.is_success() {
            return Ok(answer);
        }
        let reason = message_in(&answer);
        Err(match status {
            StatusCode::UNAUTHORIZED => HostingError::AccountNotAccepted { server: server() },
            _ if is_too_many(&answer) => HostingError::TooManyRequests,
            StatusCode::FORBIDDEN => not_allowed(reason.unwrap_or_default()),
            StatusCode::NOT_FOUND => HostingError::NotFound {
                what: reason.unwrap_or_else(|| "it".to_owned()),
            },
            StatusCode::BAD_REQUEST
            | StatusCode::METHOD_NOT_ALLOWED
            | StatusCode::NOT_ACCEPTABLE
            | StatusCode::CONFLICT
            | StatusCode::UNPROCESSABLE_ENTITY => match reason {
                Some(reason) => HostingError::Refused { status, reason },
                None => answer.invalid("refused without a reason"),
            },
            _ => answer.invalid(reason.unwrap_or_else(|| "no reason".to_owned())),
        })
    }
}

/// GitHub dice così anche che è finito il numero di richieste di un'ora.
fn is_too_many(answer: &Answer) -> bool {
    answer.status == StatusCode::TOO_MANY_REQUESTS
        || (answer.status == StatusCode::FORBIDDEN
            && (answer.header("retry-after").is_some()
                || answer.header("x-ratelimit-remaining") == Some("0")))
}

/// Il testo che spiega un rifiuto. Lo scrive il servizio, a volte con parole di chi amministra il progetto.
fn message_in(answer: &Answer) -> Option<String> {
    let content = answer.json().ok()?;
    let found = ["message", "error_description", "error"]
        .into_iter()
        .map(|name| &content[name])
        .find(|value| !value.is_null())?;
    let mut texts = Vec::new();
    collect_texts(found, &mut texts);
    // GitHub dice prima che qualcosa non va, e poi che cosa.
    let details = content["errors"].as_array().into_iter().flatten();
    let details = details.filter_map(|detail| detail["message"].as_str().or(detail.as_str()));
    texts.extend(details.map(str::to_owned));
    (!texts.is_empty()).then(|| brief(&texts.join("\n")))
}

/// GitLab può rispondere con un testo, un elenco, o un elenco per ogni campo sbagliato.
fn collect_texts(value: &Value, texts: &mut Vec<String>) {
    match value {
        Value::String(text) => texts.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| collect_texts(item, texts)),
        Value::Object(fields) => fields.values().for_each(|item| collect_texts(item, texts)),
        _ => {}
    }
}

/// Motivo per cui una domanda in GraphQL non ha avuto risposta.
fn failure_in(error: &Value) -> HostingError {
    let reason = brief(error["message"].as_str().unwrap_or("no reason"));
    match error["type"].as_str() {
        Some("NOT_FOUND") => HostingError::NotFound { what: reason },
        Some("FORBIDDEN" | "INSUFFICIENT_SCOPES") => not_allowed(reason),
        Some("RATE_LIMITED") => HostingError::TooManyRequests,
        _ => HostingError::Refused {
            status: StatusCode::OK,
            reason,
        },
    }
}

/// Che c'entra un'organizzazione GitHub lo dice solo a parole.
fn not_allowed(reason: String) -> HostingError {
    if reason.contains("OAuth App access restrictions") {
        HostingError::OrganizationNotApproved { reason }
    } else {
        HostingError::NotAllowed { reason }
    }
}
