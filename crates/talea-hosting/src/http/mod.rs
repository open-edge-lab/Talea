//! Domande a un servizio, una risposta alla volta.
//!
//! Non segue mai un rinvio: porterebbe il token dell'utente dove dice chi risponde. E legge solo fino a un certo punto,
//! perché una risposta può anche non finire.

mod connector;
mod failure;
#[cfg(test)]
mod tests;

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::Bytes;
use hyper::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderValue, USER_AGENT};
use hyper::{HeaderMap, Method, Request, StatusCode, Uri};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use rustls::ClientConfig;
use rustls_platform_verifier::BuilderVerifierExt;
use serde::de::DeserializeOwned;
use serde_json::Value;
use talea_core::{SecretText, product};

use self::connector::Connector;
use crate::error::{HostingError, brief};

/// Quanto può pesare una risposta. La descrizione più lunga sta in pochi KB, ma un elenco ne ha molte.
const LARGEST_ANSWER: usize = 8 * 1024 * 1024;

/// Oltre, l'utente crede che si sia bloccato tutto.
const PATIENCE: Duration = Duration::from_secs(30);

/// Chi parla con i servizi. Le copie condividono le connessioni già aperte.
#[derive(Clone)]
pub struct HttpClient {
    client: Client<HttpsConnector<Connector>, Full<Bytes>>,
    patience: Duration,
}

/// Domanda da fare. L'indirizzo lo compone sempre Talea.
#[derive(Debug)]
pub struct Question {
    method: Method,
    address: String,
    headers: HeaderMap,
    content: Bytes,
    largest_answer: usize,
}

#[derive(Debug)]
pub struct Answer {
    /// Server che ha risposto, per dirlo se qualcosa non va.
    pub server: String,
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub content: Bytes,
}

impl HttpClient {
    /// Usa i certificati e il proxy di questo computer.
    pub fn new() -> Result<Self, HostingError> {
        let invalid = |error: rustls::Error| HostingError::ServerNotTrusted {
            server: "every server".to_owned(),
            reason: format!("the certificates of this computer cannot be used: {error}"),
        };
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let certificates = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .and_then(BuilderVerifierExt::with_platform_verifier)
            .map_err(invalid)?
            .with_no_client_auth();
        let https = HttpsConnectorBuilder::new()
            .with_tls_config(certificates)
            // Senza protezione si parla solo con questo computer: lo garantisce `ServerAddress`.
            .https_or_http()
            .enable_http1()
            .wrap_connector(Connector::of_this_computer());
        Ok(Self {
            client: Client::builder(TokioExecutor::new()).build(https),
            patience: PATIENCE,
        })
    }

    /// Per chi non può aspettare tanto, come le prove.
    #[must_use]
    pub fn waiting_at_most(self, patience: Duration) -> Self {
        Self { patience, ..self }
    }

    pub(crate) async fn ask(&self, question: Question) -> Result<Answer, HostingError> {
        let Question {
            method,
            address,
            headers,
            content,
            largest_answer,
        } = question;
        let invalid = |reason: String| HostingError::InvalidAnswer {
            server: address.clone(),
            reason,
        };
        let uri: Uri = address
            .parse()
            .map_err(|_| invalid("it is not an address".to_owned()))?;
        let server = uri.host().unwrap_or_default().to_owned();
        let mut request = Request::builder()
            .method(&method)
            .uri(&uri)
            .body(Full::new(content))
            .map_err(|error| invalid(error.to_string()))?;
        *request.headers_mut() = headers;
        let conversation = async {
            let answer = self.client.request(request).await;
            let answer = answer.map_err(|error| failure::of_connection(&server, &error))?;
            let (head, body) = answer.into_parts();
            let content = Limited::new(body, largest_answer).collect().await;
            let content = content.map_err(|error| {
                if error.downcast_ref::<LengthLimitError>().is_some() {
                    HostingError::InvalidAnswer {
                        server: server.clone(),
                        reason: format!("it is longer than {largest_answer} bytes"),
                    }
                } else {
                    failure::of_connection(&server, &*error)
                }
            })?;
            Ok(Answer {
                server: server.clone(),
                status: head.status,
                headers: head.headers,
                content: content.to_bytes(),
            })
        };
        let answer = tokio::time::timeout(self.patience, conversation).await;
        let answer = answer.unwrap_or_else(|_| {
            Err(HostingError::TimedOut {
                server: server.clone(),
                limit: self.patience,
            })
        });
        let status = answer.as_ref().ok().map(|answer| answer.status.as_u16());
        tracing::debug!(%method, server, path = uri.path(), status, "a service was asked");
        answer
    }
}

impl fmt::Debug for HttpClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpClient")
            .field("patience", &self.patience)
            .finish_non_exhaustive()
    }
}

impl Question {
    pub fn new(method: Method, address: String) -> Self {
        let mut headers = HeaderMap::new();
        let name = format!("{}/{}", product::NAME, product::VERSION);
        // Senza, GitHub non risponde.
        if let Ok(name) = HeaderValue::from_str(&name) {
            headers.insert(USER_AGENT, name);
        }
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        Self {
            method,
            address,
            headers,
            content: Bytes::new(),
            largest_answer: LARGEST_ANSWER,
        }
    }

    /// Per ciò che pesa molto meno di un elenco.
    #[must_use]
    pub fn answered_within(self, largest_answer: usize) -> Self {
        Self {
            largest_answer,
            ..self
        }
    }

    /// Un modulo compilato, come vuole chi dà i token.
    pub fn filled_in(address: String, fields: &[(&str, &str)]) -> Self {
        let fields = fields.iter();
        let fields = fields.map(|(name, value)| format!("{name}={}", encoded(value)));
        let mut question = Self::new(Method::POST, address);
        let kind = HeaderValue::from_static("application/x-www-form-urlencoded");
        question.headers.insert(CONTENT_TYPE, kind);
        question.content = Bytes::from(fields.collect::<Vec<_>>().join("&"));
        question
    }

    #[must_use]
    pub fn about(mut self, content: &Value) -> Self {
        let kind = HeaderValue::from_static("application/json");
        self.headers.insert(CONTENT_TYPE, kind);
        self.content = Bytes::from(content.to_string());
        self
    }

    /// Niente se il token contiene ciò che un'intestazione non può avere: non l'ha dato nessun servizio.
    pub fn signed(mut self, token: &SecretText) -> Option<Self> {
        let mut value = HeaderValue::from_str(&format!("Bearer {}", token.reveal())).ok()?;
        value.set_sensitive(true);
        self.headers.insert(AUTHORIZATION, value);
        Some(self)
    }
}

/// Testo da mettere dentro un indirizzo, o in un modulo, senza che cambi significato.
pub fn encoded(text: &str) -> String {
    let encode = |byte: u8| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            char::from(byte).to_string()
        } else {
            format!("%{byte:02X}")
        }
    };
    text.bytes().map(encode).collect()
}

impl Answer {
    /// Il contenuto, se è come ci si aspetta.
    pub fn read<T: DeserializeOwned>(&self) -> Result<T, HostingError> {
        serde_json::from_value(self.json()?).map_err(|error| self.invalid(error))
    }

    pub fn json(&self) -> Result<Value, HostingError> {
        serde_json::from_slice(&self.content).map_err(|_| {
            // Di solito è una pagina: quella di una rete che chiede di accedere, o di un server in manutenzione.
            self.invalid("it is not JSON")
        })
    }

    pub fn invalid(&self, reason: impl fmt::Display) -> HostingError {
        HostingError::InvalidAnswer {
            server: self.server.clone(),
            reason: format!(
                "{} (status {})",
                brief(&reason.to_string()),
                self.status.as_u16()
            ),
        }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str().ok()
    }
}
