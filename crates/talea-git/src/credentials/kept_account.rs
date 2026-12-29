//! Account che stanno nei portachiavi dell'utente: chiederli, e dire com'è andata.
//!
//! Di solito lo fa git, che però consegna l'account che ha funzionato a tutti i portachiavi che conosce: anche a chi lo
//! scrive in chiaro in un file. Dove quell'account lo dà Talea, a loro ci pensa lei.

use std::time::Duration;

use talea_core::{RepositoryLayout, SecretText};
use tokio_util::sync::CancellationToken;

use super::AccountPlace;
use crate::error::GitError;
use crate::runner::ChangingGit;

const COMMAND: &str = "credential";

/// Un portachiavi può metterci qualche secondo a partire. Se non risponde non sa nulla.
const PATIENCE: Duration = Duration::from_secs(60);

/// Un account, con le parole di chi lo conserva.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptAccount {
    pub user: String,
    pub password: SecretText,
    /// Tutto ciò che ha risposto: serve a lui per riconoscerlo, e può contenere anche il modo di rinnovarlo.
    whole: SecretText,
}

/// Che cosa ne ha detto il server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Accepted,
    Refused,
}

impl KeptAccount {
    /// Un account scritto dall'utente. Niente se contiene un a capo: git leggerebbe altro.
    pub fn written(place: &AccountPlace, user: &str, password: &SecretText) -> Option<Self> {
        let text = password.reveal();
        let is_line = |text: &str| !text.contains(['\n', '\r', '\0']);
        (is_line(user) && is_line(text)).then(|| Self {
            user: user.to_owned(),
            password: password.clone(),
            whole: SecretText::new(format!(
                "{}username={user}\npassword={text}\n",
                described(place)
            )),
        })
    }

    /// Lo chiede ai portachiavi dell'utente, senza aprire finestre. Niente se nessuno lo conosce.
    pub async fn find(
        git: &ChangingGit,
        repository: &RepositoryLayout,
        place: &AccountPlace,
        user: Option<&str>,
    ) -> Result<Option<Self>, GitError> {
        let user = user.filter(|user| !user.contains(['\n', '\r', '\0']));
        let user = user.map(|user| format!("username={user}\n"));
        let request = format!("{}{}\n", described(place), user.unwrap_or_default());
        // Se chi lo voleva se ne va, o ci vuole troppo, non lo si aspetta più.
        let interruption = CancellationToken::new();
        let _guard = interruption.clone().drop_guard();
        let asking = git.change(repository, COMMAND, ["fill"]);
        let asking = asking
            .without_stage()
            .asking_nobody()
            .in_secret()
            .interruptible(&interruption)
            .about(request.into_bytes());
        let Ok(answer) = tokio::time::timeout(PATIENCE, asking.answer()).await else {
            tracing::warn!("the keychains did not answer in time");
            return Ok(None);
        };
        let answer = answer?;
        if answer.exit_code != Some(0) {
            return Ok(None);
        }
        Ok(Self::read(answer.stdout))
    }

    fn read(answer: Vec<u8>) -> Option<Self> {
        let whole = String::from_utf8(answer).ok()?;
        let named = |name: &str| {
            let mut lines = whole.lines();
            lines.find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
        };
        let (user, password) = (named("username")?, named("password")?);
        Some(Self {
            user: user.to_owned(),
            password: SecretText::new(password),
            whole: SecretText::new(whole.clone()),
        })
    }

    /// Dice ai portachiavi se l'account funziona: lo conservano, o lo dimenticano.
    pub async fn tell(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
        verdict: Verdict,
    ) -> Result<(), GitError> {
        let step = match verdict {
            Verdict::Accepted => "approve",
            Verdict::Refused => "reject",
        };
        let input = format!("{}\n", self.whole.reveal());
        let telling = git.change(repository, COMMAND, [step]);
        // Intanto un altro comando può scrivere i file della cartella, per minuti: qui non importa.
        let telling = telling.without_stage().asking_nobody().in_secret();
        telling.about(input.into_bytes()).run().await.map(drop)
    }
}

/// Le righe con cui git indica un posto.
fn described(place: &AccountPlace) -> String {
    let AccountPlace {
        protocol,
        host,
        path,
    } = place;
    let path = path.as_ref().map(|path| format!("path={path}\n"));
    let path = path.unwrap_or_default();
    format!("protocol={protocol}\nhost={host}\n{path}")
}

#[cfg(test)]
mod tests {
    use talea_core::SecretText;

    use super::{AccountPlace, KeptAccount};

    #[test]
    fn an_account_keeps_the_words_of_its_keychain() {
        let answer = "protocol=https\nhost=a.b\nusername=me\npassword=x=y\noauth_refresh_token=z\n";
        let account = KeptAccount::read(answer.as_bytes().to_vec()).unwrap();
        assert_eq!(account.user, "me");
        assert_eq!(account.password, SecretText::new("x=y"));
        assert_eq!(account.whole.reveal(), answer);
        assert!(!format!("{account:?}").contains("x=y"));
        for missing in ["username=me\n", "password=x\n", ""] {
            assert_eq!(KeptAccount::read(missing.as_bytes().to_vec()), None);
        }
    }

    #[test]
    fn a_written_account_cannot_add_lines() {
        let place = AccountPlace::new("https", "a.b", Some("team/app")).unwrap();
        let account = KeptAccount::written(&place, "me", &SecretText::new("one two")).unwrap();
        let expected = "protocol=https\nhost=a.b\npath=team/app\nusername=me\npassword=one two\n";
        assert_eq!(account.whole.reveal(), expected);
        for (user, password) in [("me\nhost=c.d", "x"), ("me", "x\nhost=c.d")] {
            let password = SecretText::new(password);
            assert_eq!(KeptAccount::written(&place, user, &password), None);
        }
    }
}
