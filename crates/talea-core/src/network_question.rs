//! Domande di git, o di ssh, per collegarsi a un server.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Domanda che aspetta una risposta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct NetworkQuestion {
    /// Da indicare rispondendo: nel frattempo la domanda può essere un'altra.
    pub id: u64,
    pub about: QuestionAbout,
}

/// I testi li decide chi fa la domanda: anche un server, o il repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum QuestionAbout {
    /// Password, o token personale. Se manca il nome va chiesto anche quello.
    Account {
        server: String,
        user: Option<String>,
        /// Vero se git la può conservare nel portachiavi di questo computer.
        can_be_kept: bool,
        /// Vero se passerebbe in chiaro dalla rete: la potrebbe leggere chiunque.
        is_exposed: bool,
    },
    /// La chiave con cui ci si fa riconoscere è protetta.
    Passphrase { key: String },
    /// Un server di ssh mai visto prima, da confrontare con l'impronta che pubblica.
    UnknownServer { server: String, fingerprint: String },
    /// Un'altra domanda di ssh, com'è scritta: l'autore può essere il server.
    Other { text: String },
}

/// Risposta dell'utente.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum QuestionAnswer {
    Account {
        user: String,
        password: SecretText,
        is_kept: bool,
    },
    Text {
        text: SecretText,
    },
    /// Il server è proprio quello.
    Confirmed,
    /// Non vuole rispondere: il comando non riuscirà.
    Refused,
}

/// Testo che non deve comparire nei log.
#[derive(Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct SecretText(String);

impl SecretText {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Solo per consegnarlo a chi l'ha chiesto.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretText(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::{QuestionAnswer, SecretText};

    #[test]
    fn passwords_are_never_printed() {
        let answer = QuestionAnswer::Account {
            user: "giulia".to_owned(),
            password: SecretText::new("open sesame"),
            is_kept: true,
        };
        let printed = format!("{answer:?}");
        assert!(printed.contains("giulia") && !printed.contains("sesame"));
        // Nemmeno se la richiesta è sbagliata.
        let wrong =
            r#"{"kind":"account","user":"giulia","password":["open sesame"],"isKept":true}"#;
        let error = serde_json::from_str::<QuestionAnswer>(wrong).unwrap_err();
        assert!(!error.to_string().contains("sesame"), "{error}");
    }
}
