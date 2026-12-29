//! Accesso con un codice da confermare sul sito: la password la vede solo il servizio.

use std::time::{Duration, Instant};

use serde_json::Value;
use talea_core::{HostingService, SecretText};

use crate::access::{Access, refusal_in};
use crate::error::HostingError;
use crate::http::{Answer, HttpClient, Question};
use crate::site::HostingSite;

/// Se il servizio non dice ogni quanto chiedere.
const USUAL_PAUSE: Duration = Duration::from_secs(5);
/// Nemmeno se lo dice si chiede più spesso.
const SHORTEST_PAUSE: Duration = Duration::from_millis(100);
/// Nessun codice dura di più.
const LONGEST_VALIDITY: Duration = Duration::from_hours(1);

/// Codice che l'utente scrive sul sito.
#[derive(Debug, Clone)]
pub struct SignInCode {
    /// Come `ABCD-1234`.
    pub user_code: String,
    /// Pagina in cui scriverlo.
    pub page: String,
    /// Con che cosa Talea chiede se è stato confermato.
    device_code: SecretText,
    pause: Duration,
    ends_at: Instant,
}

/// Che cosa ne ha fatto l'utente.
#[derive(Debug, PartialEq, Eq)]
pub enum SignInAnswer {
    Confirmed(Access),
    Refused,
    /// Non ha risposto in tempo.
    Expired,
}

/// Permessi da chiedere. `repo` e `api` comprendono i progetti privati: più stretti di così non ce n'è.
fn permissions(service: HostingService) -> &'static str {
    match service {
        // `workflow` serve per inviare modifiche alle GitHub Actions, `read:org` per vedere i gruppi di revisori.
        HostingService::GitHub => "repo workflow read:org",
        HostingService::GitLab => "api write_repository",
    }
}

/// Chiede un codice. `app` è l'identificativo di Talea in quel servizio.
pub async fn ask_sign_in_code(
    http: &HttpClient,
    site: &HostingSite,
    app: &str,
) -> Result<SignInCode, HostingError> {
    let fields = [("client_id", app), ("scope", permissions(site.service))];
    let question = Question::filled_in(site.sign_in_codes(), &fields);
    let answer = http.ask(question).await?;
    if let Some(refusal) = refusal_in(&answer)? {
        return Err(HostingError::Refused {
            status: answer.status,
            reason: refusal.reason,
        });
    }
    read_code(&answer, site)
}

fn read_code(answer: &Answer, site: &HostingSite) -> Result<SignInCode, HostingError> {
    let content = answer.json()?;
    let text = |name: &str| content[name].as_str().filter(|text| !text.is_empty());
    let missing = |name: &str| answer.invalid(format!("there is no {name}"));
    let user_code = text("user_code").ok_or_else(|| missing("user_code"))?;
    let device_code = text("device_code").ok_or_else(|| missing("device_code"))?;
    // Se il servizio ne ha una con il codice già scritto è più comoda. Ma deve stare sul suo server.
    let page = ["verification_uri_complete", "verification_uri"]
        .into_iter()
        .find_map(text)
        .ok_or_else(|| missing("verification_uri"))?;
    let rest = page.strip_prefix(site.server.as_str());
    if rest.is_none_or(|rest| !rest.starts_with('/') || rest.contains(char::is_control)) {
        return Err(answer.invalid("the page belongs to another server"));
    }
    let seconds = |name: &str| content[name].as_u64().map(Duration::from_secs);
    let validity = seconds("expires_in").unwrap_or(LONGEST_VALIDITY);
    Ok(SignInCode {
        user_code: user_code.to_owned(),
        page: page.to_owned(),
        device_code: SecretText::new(device_code),
        pause: seconds("interval")
            .unwrap_or(USUAL_PAUSE)
            .clamp(SHORTEST_PAUSE, LONGEST_VALIDITY),
        ends_at: Instant::now() + validity.min(LONGEST_VALIDITY),
    })
}

/// Aspetta che l'utente confermi il codice, o che scada. Se la rete manca per un po' continua a provare.
pub async fn await_sign_in(
    http: &HttpClient,
    site: &HostingSite,
    app: &str,
    code: &SignInCode,
) -> Result<SignInAnswer, HostingError> {
    let mut pause = code.pause;
    loop {
        tokio::time::sleep(pause).await;
        if Instant::now() >= code.ends_at {
            return Ok(SignInAnswer::Expired);
        }
        let question = Question::filled_in(
            site.tokens(),
            &[
                ("client_id", app),
                ("device_code", code.device_code.reveal()),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ],
        );
        let answer = match http.ask(question).await {
            Err(HostingError::Unreachable { .. } | HostingError::TimedOut { .. }) => continue,
            answer => answer?,
        };
        let Some(refusal) = refusal_in(&answer)? else {
            return Access::from_answer(&answer).map(SignInAnswer::Confirmed);
        };
        match refusal.code.as_str() {
            "authorization_pending" => {}
            "slow_down" => pause = longer_pause(pause, &refusal.content),
            "expired_token" => return Ok(SignInAnswer::Expired),
            "access_denied" => return Ok(SignInAnswer::Refused),
            _ => {
                return Err(HostingError::Refused {
                    status: answer.status,
                    reason: refusal.reason,
                });
            }
        }
    }
}

/// Lo standard vuole cinque secondi in più. GitHub dice quanti in tutto.
fn longer_pause(pause: Duration, answer: &Value) -> Duration {
    let wanted = answer["interval"].as_u64().map(Duration::from_secs);
    wanted.map_or(pause + USUAL_PAUSE, |wanted| wanted.max(pause))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use super::longer_pause;

    #[test]
    fn who_is_asked_to_slow_down_never_goes_faster() {
        let pause = Duration::from_secs(7);
        for (answer, expected) in [
            (json!({}), 12),
            (json!({ "interval": 10 }), 10),
            (json!({ "interval": 1 }), 7),
        ] {
            assert_eq!(longer_pause(pause, &answer).as_secs(), expected);
        }
    }
}
