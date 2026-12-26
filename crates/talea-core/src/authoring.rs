//! Ciò che l'utente scrive per creare un commit.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Messaggio di un commit: ha sempre un titolo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
pub struct CommitMessage(String);

#[derive(Debug, Error)]
#[error("a commit needs a message without null characters")]
pub struct InvalidMessage;

impl CommitMessage {
    pub fn parse(text: impl Into<String>) -> Option<Self> {
        let text = text.into();
        (!text.trim().is_empty() && !text.contains('\0')).then_some(Self(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Prima riga con del testo.
    pub fn subject(&self) -> &str {
        let mut lines = self.0.lines().map(str::trim);
        lines.find(|line| !line.is_empty()).unwrap_or_default()
    }
}

impl TryFrom<String> for CommitMessage {
    type Error = InvalidMessage;

    fn try_from(text: String) -> Result<Self, InvalidMessage> {
        Self::parse(text).ok_or(InvalidMessage)
    }
}

impl From<CommitMessage> for String {
    fn from(message: CommitMessage) -> Self {
        message.0
    }
}

/// Nome ed email di chi firma i commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "WrittenIdentity")]
pub struct Identity {
    name: String,
    email: String,
}

/// Identità come l'ha scritta l'utente, ancora da controllare.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WrittenIdentity {
    pub name: String,
    pub email: String,
}

/// Identità come la conosce git: può mancarne una parte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct KnownIdentity {
    pub name: Option<String>,
    pub email: Option<String>,
}

/// Per quali repository vale un'identità.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IdentityScope {
    /// Tutti quelli dell'utente su questo PC.
    Everywhere,
    OnlyHere,
}

#[derive(Debug, Error)]
#[error("an identity needs a name and an email on one line each")]
pub struct InvalidIdentity;

impl Identity {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn email(&self) -> &str {
        &self.email
    }
}

impl TryFrom<WrittenIdentity> for Identity {
    type Error = InvalidIdentity;

    fn try_from(written: WrittenIdentity) -> Result<Self, InvalidIdentity> {
        let clean = |text: String| {
            let text = text.trim().to_owned();
            // Git userebbe `<` e `>` per capire dove finisce il nome.
            let is_plain = !text.contains(|character: char| {
                character.is_control() || matches!(character, '<' | '>')
            });
            (is_plain && !text.is_empty()).then_some(text)
        };
        let (name, email) = (clean(written.name), clean(written.email));
        name.zip(email)
            .map(|(name, email)| Self { name, email })
            .ok_or(InvalidIdentity)
    }
}

#[cfg(test)]
mod tests {
    use super::{CommitMessage, Identity};

    #[test]
    fn a_message_has_a_subject() {
        for empty in ["", "  \n\t\n", "a\0b"] {
            assert!(CommitMessage::parse(empty).is_none(), "{empty:?}");
        }
        let message = CommitMessage::parse("\n  Subject \n\nBody\n").unwrap();
        assert_eq!(message.subject(), "Subject");
        assert_eq!(message.as_str(), "\n  Subject \n\nBody\n");
    }

    #[test]
    fn an_identity_is_complete_and_on_one_line() {
        let read = |json: &str| serde_json::from_str::<Identity>(json);
        let identity = read(r#"{ "name": " Zoë ", "email": "zoe@example.com" }"#).unwrap();
        assert_eq!(
            (identity.name(), identity.email()),
            ("Zoë", "zoe@example.com")
        );
        for wrong in [
            r#"{ "name": "Zoë", "email": "" }"#,
            r#"{ "name": " ", "email": "zoe@example.com" }"#,
            r#"{ "name": "Zoë\nX", "email": "zoe@example.com" }"#,
            r#"{ "name": "Zoë <x>", "email": "zoe@example.com" }"#,
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }
}
