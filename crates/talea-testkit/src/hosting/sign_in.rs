//! Come ci si fa riconoscere da un servizio finto: un codice da confermare sul sito, e i token che ne nascono.

use serde_json::{Value, json};

use super::{HostingKind, HostingServer, Reply, Site};
use crate::http::Request;

/// Un codice da confermare, e che cosa ne ha fatto l'utente.
#[derive(Debug)]
struct Code {
    device: String,
    user: String,
    choice: Choice,
}

#[derive(Debug, PartialEq)]
enum Choice {
    Waiting,
    Confirmed(String),
    Refused,
    Expired,
}

#[derive(Debug)]
struct Access {
    login: String,
    token: String,
    /// Manca ai token personali, e ai servizi che non lo danno.
    renewal: Option<String>,
    is_accepted: bool,
}

#[derive(Debug)]
pub struct Accesses {
    codes: Vec<Code>,
    given: Vec<Access>,
    /// Quanto dura un token, in secondi.
    lasting: u64,
    can_be_renewed: bool,
    /// Volte in cui chiedere se il codice è stato confermato è stato troppo presto.
    is_slowing_down: bool,
    count: usize,
}

impl Default for Accesses {
    fn default() -> Self {
        Self {
            codes: Vec::new(),
            given: Vec::new(),
            lasting: 7200,
            can_be_renewed: true,
            is_slowing_down: false,
            count: 0,
        }
    }
}

impl Accesses {
    pub fn login_of(&self, token: &str) -> Option<String> {
        let mut given = self.given.iter();
        let found = given.find(|access| access.is_accepted && access.token == token)?;
        Some(found.login.clone())
    }

    fn next(&mut self, kind: &str) -> String {
        self.count += 1;
        format!("{kind}-{}", self.count)
    }

    fn give(&mut self, login: &str) -> Value {
        let token = self.next("access");
        let renewal = self.can_be_renewed.then(|| self.next("renewal"));
        self.given.push(Access {
            login: login.to_owned(),
            token: token.clone(),
            renewal: renewal.clone(),
            is_accepted: true,
        });
        let mut answer = json!({ "access_token": token, "token_type": "bearer", "scope": "repo" });
        if let Some(renewal) = renewal {
            answer["expires_in"] = json!(self.lasting);
            answer["refresh_token"] = json!(renewal);
        }
        answer
    }

    /// Vale una volta sola, e toglie valore anche al token di prima.
    fn renew(&mut self, renewal: &str) -> Option<Value> {
        let mut given = self.given.iter_mut();
        let old = given.find(|access| access.renewal.as_deref() == Some(renewal))?;
        old.is_accepted = false;
        old.renewal = None;
        let login = old.login.clone();
        Some(self.give(&login))
    }
}

impl Site {
    pub(super) fn offer_code(&mut self) -> Reply {
        let device = self.accesses.next("device");
        let user = format!("ABCD-{:04}", self.accesses.count);
        self.accesses.codes.push(Code {
            device: device.clone(),
            user: user.clone(),
            choice: Choice::Waiting,
        });
        let page = match self.kind {
            HostingKind::GitHub => "/login/device",
            HostingKind::GitLab => "/oauth/device",
        };
        let page = format!("{}{page}", self.address);
        // Gli intervalli veri sono di 5 secondi: le prove non aspettano.
        Reply::json(
            200,
            &json!({
                "device_code": device,
                "user_code": user,
                "verification_uri": page,
                "verification_uri_complete": format!("{page}?user_code={user}"),
                "expires_in": 900,
                "interval": 0,
            }),
        )
    }

    pub(super) fn give_token(&mut self, request: &Request) -> Reply {
        let field = |name| request.field(name).unwrap_or_default();
        let kind = field("grant_type");
        let given = match kind.as_str() {
            "urn:ietf:params:oauth:grant-type:device_code" => {
                self.token_for_code(&field("device_code"))
            }
            "refresh_token" => {
                self.accesses
                    .renew(&field("refresh_token"))
                    .ok_or(match self.kind {
                        HostingKind::GitHub => "bad_refresh_token",
                        HostingKind::GitLab => "invalid_grant",
                    })
            }
            _ => Err("unsupported_grant_type"),
        };
        match given {
            Ok(answer) => Reply::json(200, &answer),
            Err(error) => {
                // GitHub risponde 200 anche quando rifiuta.
                let code = match self.kind {
                    HostingKind::GitHub => 200,
                    HostingKind::GitLab => 400,
                };
                let content = json!({ "error": error, "error_description": error, "interval": 0 });
                Reply::json(code, &content)
            }
        }
    }

    fn token_for_code(&mut self, device: &str) -> Result<Value, &'static str> {
        if std::mem::take(&mut self.accesses.is_slowing_down) {
            return Err("slow_down");
        }
        let mut codes = self.accesses.codes.iter();
        let position = codes.position(|code| code.device == device);
        let position = position.ok_or("incorrect_device_code")?;
        match &self.accesses.codes[position].choice {
            Choice::Waiting => Err("authorization_pending"),
            Choice::Refused => Err("access_denied"),
            Choice::Expired => Err("expired_token"),
            Choice::Confirmed(login) => {
                let login = login.clone();
                self.accesses.codes.remove(position);
                Ok(self.accesses.give(&login))
            }
        }
    }
}

impl HostingServer {
    /// L'utente scrive il codice sul sito, e conferma.
    pub fn confirm(&self, code: &str, login: &str) {
        self.choose(code, Choice::Confirmed(login.to_owned()));
    }

    /// L'utente scrive il codice sul sito, e non dà il permesso.
    pub fn refuse(&self, code: &str) {
        self.choose(code, Choice::Refused);
    }

    /// Il codice non vale più.
    pub fn let_expire(&self, code: &str) {
        self.choose(code, Choice::Expired);
    }

    fn choose(&self, code: &str, choice: Choice) {
        let mut site = self.site();
        let mut codes = site.accesses.codes.iter_mut();
        let found = codes.find(|known| known.user == code);
        found.expect("a code of this server").choice = choice;
    }

    /// Alla prossima domanda sul codice dice di andare più piano.
    pub fn slow_down(&self) {
        self.site().accesses.is_slowing_down = true;
    }

    /// Un token creato a mano sul sito.
    pub fn give_personal_token(&self, login: &str) -> String {
        let accesses = &mut self.site().accesses;
        let token = accesses.next("personal");
        accesses.given.push(Access {
            login: login.to_owned(),
            token: token.clone(),
            renewal: None,
            is_accepted: true,
        });
        token
    }

    /// Da qui in poi i token durano questi secondi. Quelli già dati non cambiano.
    pub fn give_tokens_lasting(&self, seconds: u64) {
        self.site().accesses.lasting = seconds;
    }

    /// Da qui in poi i token non scadono, e non si rinnovano.
    pub fn give_tokens_without_renewal(&self) {
        self.site().accesses.can_be_renewed = false;
    }

    /// I token dati finora non valgono più, ma si possono rinnovare.
    pub fn expire_tokens(&self) {
        for access in &mut self.site().accesses.given {
            access.is_accepted = false;
        }
    }

    /// L'utente ha tolto il permesso a Talea.
    pub fn forget_everyone(&self) {
        self.site().accesses.given.clear();
    }

    /// Quanti token sono stati dati finora, rinnovi compresi.
    pub fn given_tokens(&self) -> usize {
        self.site().accesses.given.len()
    }
}
