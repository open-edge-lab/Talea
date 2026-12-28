//! Con che cosa git si fa riconoscere da un server.

use std::env;
use std::ffi::OsString;
use std::path::Path;

use talea_core::{RepositoryLayout, SecretText};

use crate::error::GitError;
use crate::runner::{ChangingGit, Git};
use crate::settings::{Setting, read_settings, split};

/// Dove vale un account, con le parole di git.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AccountPlace {
    /// `https`, o `http`.
    protocol: String,
    /// Server ed eventuale porta.
    host: String,
    /// Di solito manca: git lo aggiunge solo a chi vuole un account per ogni repository (`credential.useHttpPath`).
    path: Option<String>,
}

impl AccountPlace {
    /// Niente se non è un posto a cui ci si possa collegare: l'indirizzo può averlo scritto chi vuole far credere di
    /// essere un altro.
    pub fn new(protocol: &str, host: &str, path: Option<&str>) -> Option<Self> {
        // Con altri alfabeti un nome può sembrare quello di un altro: chi ne ha uno così lo scrive come `xn--…`.
        let is_plain =
            |character: char| character.is_ascii_graphic() && !r#"/\@?#'"<>%"#.contains(character);
        let is_known = ["http", "https"].contains(&protocol);
        let is_valid = is_known && !host.is_empty() && host.chars().all(is_plain);
        let path = path.filter(|path| !path.is_empty());
        let is_readable = path.is_none_or(|path| !path.contains(char::is_control));
        (is_valid && is_readable).then(|| Self {
            protocol: protocol.to_owned(),
            host: host.to_owned(),
            path: path.map(str::to_owned),
        })
    }

    /// Come lo riconosce l'utente.
    pub fn server(&self) -> String {
        match &self.path {
            Some(path) => format!("{}/{path}", self.host),
            None => self.host.clone(),
        }
    }

    /// Quello di un indirizzo come `https://me@example.com:8443/app.git`.
    fn of(url: &str) -> Option<Self> {
        let (protocol, rest) = url.split_once("://")?;
        let host = rest.split(['/', '?', '#']).next()?;
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        Self::new(protocol, host, None)
    }

    /// Vero se la password passerebbe in chiaro da una rete.
    pub fn is_exposed(&self) -> bool {
        let name = match self.host.rsplit_once(':') {
            Some((name, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => name,
            _ => &self.host,
        };
        let name = name.trim_start_matches('[').trim_end_matches(']');
        let address = name.parse::<std::net::IpAddr>();
        let is_here = name == "localhost" || address.is_ok_and(|address| address.is_loopback());
        self.protocol != "https" && !is_here
    }
}

/// Vero se collegandosi a un indirizzo una password passerebbe in chiaro da una rete.
pub fn would_expose_account(url: &str) -> bool {
    url.starts_with("http://") && AccountPlace::of(url).is_none_or(|place| place.is_exposed())
}

/// Portachiavi in cui git conserva gli account che hanno funzionato. Possono essere diversi da un server all'altro.
#[derive(Debug, Clone, Default)]
pub struct Keychains(Vec<Keychain>);

#[derive(Debug, Clone)]
struct Keychain {
    /// Manca se vale per tutti gli indirizzi.
    address: Option<String>,
    /// Uno vuoto cancella quelli scritti prima.
    helper: String,
}

impl Keychains {
    pub async fn read(git: &Git, repository: &RepositoryLayout) -> Result<Self, GitError> {
        Ok(Self::among(&read_settings(git, repository).await?))
    }

    fn among(settings: &[Setting]) -> Self {
        let known = settings.iter().filter_map(|setting| {
            let ("credential", address, "helper") = split(&setting.key) else {
                return None;
            };
            Some(Keychain {
                address: address.map(str::to_owned),
                helper: setting.value.clone(),
            })
        });
        Self(known.collect())
    }

    /// Vero se ce n'è uno per questo posto.
    pub fn include(&self, place: &AccountPlace) -> bool {
        let known = self.0.iter();
        let mut known = known.filter(|known| {
            let address = known.address.as_deref();
            address.is_none_or(|address| is_about(address, place))
        });
        known
            .next_back()
            .is_some_and(|last| !last.helper.is_empty())
    }
}

/// Vero se un'impostazione scritta per un indirizzo, come `https://*.example.com`, vale per questo posto. Il percorso non
/// si guarda: git ne tiene conto, ma qui serve solo a dire all'utente dove finirà la password.
fn is_about(address: &str, place: &AccountPlace) -> bool {
    let (protocol, rest) = match address.split_once("://") {
        Some((protocol, rest)) => (Some(protocol), rest),
        None => (None, address),
    };
    let host = rest.split('/').next().unwrap_or(rest);
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let is_same_name =
        |(wanted, name): (&str, &str)| wanted == "*" || wanted.eq_ignore_ascii_case(name);
    let is_same_host = host.split('.').count() == place.host.split('.').count()
        && host.split('.').zip(place.host.split('.')).all(is_same_name);
    protocol.is_none_or(|protocol| protocol.eq_ignore_ascii_case(&place.protocol))
        && (host.is_empty() || is_same_host)
}

/// Toglie dai portachiavi un account che l'utente non vuole conservare: git ce lo mette appena funziona.
pub async fn forget_account(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    place: &AccountPlace,
    user: &str,
    password: &SecretText,
) -> Result<(), GitError> {
    let password = password.reveal();
    if [user, password]
        .into_iter()
        .any(|text| text.contains(['\n', '\r', '\0']))
    {
        // Git leggerebbe altro: ma allora non lo ha nemmeno conservato.
        return Ok(());
    }
    let AccountPlace {
        protocol,
        host,
        path,
    } = place;
    let path = path.as_ref().map(|path| format!("path={path}\n"));
    let path = path.unwrap_or_default();
    let input =
        format!("protocol={protocol}\nhost={host}\n{path}username={user}\npassword={password}\n\n");
    let change = git.change(repository, "credential", ["reject"]);
    change.about(input.into_bytes()).run().await.map(drop)
}

/// Comando con cui ssh non chiede nulla: chi non viene riconosciuto da sé non insiste. Niente se l'utente ne usa uno
/// diverso, di cui non si conoscono le opzioni.
pub async fn read_silent_ssh(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Option<OsString>, GitError> {
    let settings = read_settings(git, repository).await?;
    let last = |key: &str| {
        let found = settings.iter().rfind(|setting| setting.key == key);
        found.map(|setting| setting.value.clone())
    };
    let is_another_kind =
        last("ssh.variant").is_some_and(|kind| !["auto", "ssh"].contains(&&*kind));
    let command = match env::var("GIT_SSH_COMMAND")
        .ok()
        .or_else(|| last("core.sshcommand"))
    {
        Some(command) => command,
        None if env::var_os("GIT_SSH").is_some() => return Ok(None),
        None => "ssh".to_owned(),
    };
    let is_known = !is_another_kind && is_openssh(&command);
    Ok(is_known.then(|| format!("{command} -o BatchMode=yes").into()))
}

fn is_openssh(command: &str) -> bool {
    let command = command.trim_start();
    let quote = command
        .chars()
        .next()
        .filter(|first| ["'", "\""].iter().any(|it| it.starts_with(*first)));
    let program = match quote {
        Some(quote) => command[1..].split(quote).next(),
        None => command.split_whitespace().next(),
    };
    let name = Path::new(program.unwrap_or_default()).file_stem();
    name.is_some_and(|name| name.eq_ignore_ascii_case("ssh"))
}

#[cfg(test)]
mod tests {
    use super::{AccountPlace, Keychains, is_openssh};
    use crate::settings::Setting;

    fn place(host: &str) -> AccountPlace {
        AccountPlace::new("https", host, None).unwrap()
    }

    #[test]
    fn a_deceptive_address_is_not_a_place() {
        for host in [
            "",
            "github.com/x@evil.example",
            "github.com\\x",
            "github.com evil.example",
            "github.com'",
            "github.com\u{1b}[2K",
            "github.com%2Fx",
        ] {
            assert_eq!(AccountPlace::new("https", host, None), None, "{host:?}");
        }
        assert_eq!(AccountPlace::new("ssh", "github.com", None), None);
        assert_eq!(AccountPlace::new("https", "a.b", Some("x\ny")), None);
        let one = AccountPlace::new("https", "a.b", Some("team/one.git")).unwrap();
        assert_eq!(one.server(), "a.b/team/one.git");
        assert_eq!(place("[::1]:8443").server(), "[::1]:8443");
    }

    #[test]
    fn a_password_is_exposed_only_on_a_plain_network() {
        let is_exposed = |protocol, host| {
            let place = AccountPlace::new(protocol, host, None);
            place.unwrap().is_exposed()
        };
        assert!(is_exposed("http", "example.com"));
        assert!(is_exposed("http", "localhost.example.com:80"));
        for (protocol, host) in [
            ("https", "example.com"),
            ("http", "localhost:3000"),
            ("http", "127.0.0.1:3000"),
            ("http", "[::1]:3000"),
        ] {
            assert!(!is_exposed(protocol, host), "{protocol}://{host}");
        }
    }

    #[test]
    fn every_server_can_have_its_own_keychain() {
        let keychains = |values: &[(&str, &str)]| {
            let settings = values.iter().map(|(key, value)| Setting {
                key: (*key).to_owned(),
                value: (*value).to_owned(),
                is_from_repository: false,
            });
            Keychains::among(&settings.collect::<Vec<_>>())
        };
        assert!(!keychains(&[]).include(&place("a.b")));
        assert!(keychains(&[("credential.helper", "manager")]).include(&place("a.b")));
        let removed = [("credential.helper", "manager"), ("credential.helper", "")];
        assert!(!keychains(&removed).include(&place("a.b")));

        // Tolto per un server solo.
        let without = [
            ("credential.helper", "manager"),
            ("credential.https://a.b.helper", ""),
        ];
        assert!(!keychains(&without).include(&place("a.b")));
        assert!(keychains(&without).include(&place("c.d")));

        let special = [("credential.https://*.b.helper", "store")];
        assert!(keychains(&special).include(&place("a.b")));
        assert!(!keychains(&special).include(&place("a.b.c")));
        assert!(!keychains(&special).include(&place("a.c")));
        let plain = AccountPlace::new("http", "a.b", None).unwrap();
        assert!(!keychains(&special).include(&plain));
    }

    #[test]
    fn only_openssh_understands_the_option() {
        for command in [
            "ssh",
            "ssh -i key",
            "\"C:/Program Files/OpenSSH/ssh.exe\" -4",
            "'/usr/bin/ssh'",
        ] {
            assert!(is_openssh(command), "{command}");
        }
        for command in [
            "",
            "plink",
            "tortoiseplink.exe -P 22",
            "/opt/ssh-wrapper.sh",
        ] {
            assert!(!is_openssh(command), "{command}");
        }
    }
}
