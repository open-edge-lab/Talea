//! Il permesso con cui ci si fa riconoscere, e come lo si rinnova.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hyper::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use talea_core::SecretText;

use crate::error::{HostingError, brief};
use crate::http::{Answer, HttpClient, Question};
use crate::site::HostingSite;

/// Permesso dato da un servizio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    pub token: SecretText,
    /// Con che cosa chiederne un altro. Manca ai token personali, e vale una volta sola.
    pub renewal: Option<SecretText>,
    /// Secondi dal 1970. Manca se non scade.
    pub expires_at: Option<u64>,
}

/// Come lo si scrive nel portachiavi.
#[derive(Serialize, Deserialize)]
struct Written {
    token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    renewal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<u64>,
}

impl Access {
    /// Un token creato a mano sul sito.
    pub fn personal(token: SecretText) -> Self {
        Self {
            token,
            renewal: None,
            expires_at: None,
        }
    }

    /// Vero se fra questo tempo non varrà più.
    pub fn ends_within(&self, time: Duration) -> bool {
        let limit = seconds_from_now(time);
        self.expires_at.is_some_and(|expires_at| expires_at < limit)
    }

    /// Testo da conservare nel portachiavi, e da nessun'altra parte.
    pub fn to_secret(&self) -> SecretText {
        let written = Written {
            token: self.token.reveal().to_owned(),
            renewal: self.renewal.as_ref().map(|it| it.reveal().to_owned()),
            expires_at: self.expires_at,
        };
        // Testi e numeri si possono sempre scrivere.
        SecretText::new(serde_json::to_string(&written).unwrap_or_default())
    }

    /// Niente se non è ciò che aveva scritto Talea.
    pub fn from_secret(secret: &SecretText) -> Option<Self> {
        let written: Written = serde_json::from_str(secret.reveal()).ok()?;
        Some(Self {
            token: SecretText::new(written.token),
            renewal: written.renewal.map(SecretText::new),
            expires_at: written.expires_at,
        })
    }

    pub(crate) fn from_answer(answer: &Answer) -> Result<Self, HostingError> {
        let content = answer.json()?;
        let text = |name: &str| {
            let text = content[name].as_str().filter(|text| !text.is_empty());
            text.map(SecretText::new)
        };
        let lasting = content["expires_in"]
            .as_u64()
            .filter(|lasting| *lasting > 0);
        Ok(Self {
            token: text("access_token").ok_or_else(|| answer.invalid("there is no token"))?,
            renewal: text("refresh_token"),
            expires_at: lasting.map(|lasting| seconds_from_now(Duration::from_secs(lasting))),
        })
    }
}

fn seconds_from_now(time: Duration) -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default().saturating_add(time).as_secs()
}

/// Chiede un altro permesso al posto di quello che scade. Niente se il servizio non lo dà più: bisogna accedere di
/// nuovo. `app` è l'identificativo di Talea in quel servizio.
///
/// Il vecchio smette di valere subito: ciò che arriva va conservato senza farsi interrompere.
pub async fn renew(
    http: &HttpClient,
    site: &HostingSite,
    app: &str,
    renewal: &SecretText,
) -> Result<Option<Access>, HostingError> {
    let question = Question::filled_in(
        site.tokens(),
        &[
            ("client_id", app),
            ("grant_type", "refresh_token"),
            ("refresh_token", renewal.reveal()),
        ],
    );
    let answer = http.ask(question).await?;
    match refusal_in(&answer)? {
        None => Access::from_answer(&answer).map(Some),
        Some(refusal) if ["bad_refresh_token", "invalid_grant"].contains(&&*refusal.code) => {
            Ok(None)
        }
        Some(Refusal { reason, .. }) => Err(HostingError::Refused {
            status: answer.status,
            reason,
        }),
    }
}

/// Perché un servizio non dà un token.
#[derive(Debug)]
pub(crate) struct Refusal {
    /// Parola fissa, scelta dallo standard o dal servizio.
    pub code: String,
    pub reason: String,
    pub content: Value,
}

/// GitHub risponde 200 anche quando rifiuta, GitLab no.
pub(crate) fn refusal_in(answer: &Answer) -> Result<Option<Refusal>, HostingError> {
    if answer.status == StatusCode::TOO_MANY_REQUESTS {
        return Err(HostingError::TooManyRequests);
    }
    let content = answer.json()?;
    let Some(code) = content["error"].as_str() else {
        return if answer.status == StatusCode::OK {
            Ok(None)
        } else {
            Err(answer.invalid("neither a token nor a reason"))
        };
    };
    let reason = content["error_description"].as_str().unwrap_or(code);
    Ok(Some(Refusal {
        code: code.to_owned(),
        reason: brief(reason),
        content,
    }))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use talea_core::SecretText;

    use super::Access;

    #[test]
    fn what_is_kept_is_what_was_given() {
        let access = Access {
            token: SecretText::new("t\"1"),
            renewal: Some(SecretText::new("r1")),
            expires_at: Some(12),
        };
        assert_eq!(
            Access::from_secret(&access.to_secret()),
            Some(access.clone())
        );
        assert!(access.ends_within(Duration::ZERO));
        assert!(!format!("{access:?}").contains("r1"));
        let personal = Access::personal(SecretText::new("p"));
        assert_eq!(
            Access::from_secret(&personal.to_secret()),
            Some(personal.clone())
        );
        assert!(!personal.ends_within(Duration::from_hours(9000)));
        for other in ["", "a password", "{}", "[1]"] {
            assert_eq!(Access::from_secret(&SecretText::new(other)), None);
        }
    }
}
