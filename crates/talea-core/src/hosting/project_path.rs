//! Progetto a cui porta l'indirizzo di un remoto.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{HostingService, ServerAddress};
use crate::remote_address::has_clear_server;

/// Server che per `ssh` rispondono con un altro nome, dalla porta di `https`: molte reti lasciano passare solo quella.
const OTHER_NAMES: [(&str, &str); 2] = [
    ("ssh.github.com", "github.com"),
    ("altssh.gitlab.com", "gitlab.com"),
];

/// Posto di un progetto in un servizio, come `team/app`. Su GitLab i gruppi possono essere più di uno.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String")]
pub struct ProjectPath(String);

#[derive(Debug, Error)]
#[error("a project has at least two plain names, like team/app")]
pub struct InvalidProjectPath;

impl TryFrom<String> for ProjectPath {
    type Error = InvalidProjectPath;

    fn try_from(path: String) -> Result<Self, InvalidProjectPath> {
        Self::parse(HostingService::GitLab, &path).ok_or(InvalidProjectPath)
    }
}

impl ProjectPath {
    /// Accetta solo i caratteri che i servizi ammettono in un nome.
    pub fn parse(service: HostingService, path: &str) -> Option<Self> {
        let is_name = |name: &str| {
            let is_letter = |byte: u8| byte.is_ascii_alphanumeric() || b"._-".contains(&byte);
            !["", ".", ".."].contains(&name) && name.bytes().all(is_letter)
        };
        let names = path.split('/').count();
        let is_deep_enough = match service {
            HostingService::GitHub => names == 2,
            HostingService::GitLab => names >= 2,
        };
        (is_deep_enough && path.split('/').all(is_name)).then(|| Self(path.to_owned()))
    }

    /// Vero se è lo stesso progetto: per i servizi maiuscole e minuscole non contano, e in un remoto possono essere
    /// diverse.
    pub fn is_same_as(&self, other: &str) -> bool {
        self.0.eq_ignore_ascii_case(other)
    }

    /// Progetto a cui porta l'indirizzo di un remoto, se sta proprio su quel server.
    ///
    /// Non conta con che protocollo ci si collega: qui serve solo a sapere di che progetto si parla.
    pub fn of_remote(service: HostingService, server: &ServerAddress, url: &str) -> Option<Self> {
        let place = Place::of(url)?;
        let is_same_server = match place.port {
            // `ssh` ha una porta sua, che non dice nulla.
            _ if place.is_shell => place.name() == server.name(),
            Some(port) => format!("{}:{port}", place.name()) == server.host(),
            None => place.name() == server.host(),
        };
        if !is_same_server {
            return None;
        }
        let path = match server.path() {
            "" => place.path,
            // Con `ssh` la cartella del servizio non si scrive.
            _ if place.is_shell => place.path,
            folder => place.path.strip_prefix(folder)?.strip_prefix('/')?,
        };
        let path = path.trim_end_matches('/');
        Self::parse(service, path.strip_suffix(".git").unwrap_or(path))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Nome del progetto, senza i gruppi.
    pub fn name(&self) -> &str {
        self.0.rsplit_once('/').map_or(&self.0, |(_, name)| name)
    }

    /// Chi lo possiede: una persona, un'organizzazione o un gruppo.
    pub fn owner(&self) -> &str {
        self.0.rsplit_once('/').map_or("", |(owner, _)| owner)
    }
}

impl fmt::Display for ProjectPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Ciò che dice un indirizzo.
struct Place<'a> {
    name: String,
    port: Option<&'a str>,
    path: &'a str,
    is_shell: bool,
}

impl<'a> Place<'a> {
    /// Niente se porta a una cartella, o se non è chiaro quale sia il server.
    fn of(url: &'a str) -> Option<Self> {
        if !has_clear_server(url) {
            return None;
        }
        let (server, path, is_shell) = if let Some((protocol, rest)) = url.split_once("://") {
            let is_shell = match protocol.to_ascii_lowercase().as_str() {
                "http" | "https" | "git" => false,
                "ssh" | "git+ssh" | "ssh+git" => true,
                _ => return None,
            };
            let (server, path) = rest.split_once('/')?;
            (server, path, is_shell)
        } else {
            // Come `git@github.com:team/app.git`. Una cartella ha una barra prima dei due punti, o una sola lettera.
            let (server, path) = url.split_once(':')?;
            if server.contains(['/', '\\']) || server.len() == 1 {
                return None;
            }
            (server, path.trim_start_matches('/'), true)
        };
        let server = server.rsplit_once('@').map_or(server, |(_, server)| server);
        let (name, port) = match server.split_once(':') {
            Some((name, port)) => (name, Some(port).filter(|port| !port.is_empty())),
            None => (server, None),
        };
        let usual = match url.split_once("://") {
            Some(("https", _)) => Some("443"),
            Some(("http", _)) => Some("80"),
            _ => None,
        };
        Some(Self {
            name: name.to_ascii_lowercase(),
            port: port.filter(|port| Some(*port) != usual),
            path,
            is_shell,
        })
    }

    fn name(&self) -> &str {
        let known = OTHER_NAMES.iter().find(|(other, _)| *other == self.name);
        known
            .filter(|_| self.is_shell)
            .map_or(&self.name, |(_, name)| name)
    }
}

#[cfg(test)]
mod tests {
    use super::{HostingService, ProjectPath, ServerAddress};

    fn project(service: HostingService, server: &str, url: &str) -> Option<String> {
        let server = ServerAddress::parse(server).unwrap();
        let project = ProjectPath::of_remote(service, &server, url)?;
        Some(project.as_str().to_owned())
    }

    #[test]
    fn a_remote_leads_to_a_project_whatever_its_form() {
        for url in [
            "https://github.com/team/app.git",
            "https://github.com/team/app",
            "https://github.com/team/app/",
            "https://me@github.com/team/app.git",
            "https://GitHub.com:443/team/app.git",
            "http://github.com/team/app.git",
            "git://github.com/team/app.git",
            "git@github.com:team/app.git",
            "github.com:team/app",
            "ssh://git@github.com/team/app.git",
            "ssh://git@github.com:22/team/app.git",
            "ssh://git@ssh.github.com:443/team/app.git",
        ] {
            let found = project(HostingService::GitHub, "github.com", url);
            assert_eq!(found.as_deref(), Some("team/app"), "{url}");
        }
        let url = "git@gitlab.com:team/tools/app.v2.git";
        let found = project(HostingService::GitLab, "gitlab.com", url);
        assert_eq!(found.as_deref(), Some("team/tools/app.v2"));
    }

    #[test]
    fn a_service_can_live_in_a_folder_and_on_another_port() {
        let server = "https://example.com:8443/gitlab";
        let service = HostingService::GitLab;
        for url in [
            "https://example.com:8443/gitlab/team/app.git",
            "git@example.com:team/app.git",
            "ssh://git@example.com:2222/team/app.git",
        ] {
            let found = project(service, server, url);
            assert_eq!(found.as_deref(), Some("team/app"), "{url}");
        }
        for url in [
            "https://example.com/gitlab/team/app.git",
            "https://example.com:8443/team/app.git",
            "https://example.com:8443/gitlabs/team/app.git",
        ] {
            assert_eq!(project(service, server, url), None, "{url}");
        }
    }

    #[test]
    fn what_only_looks_like_a_project_is_not_one() {
        for url in [
            "https://github.com.evil.example/team/app.git",
            "https://evil.example/github.com/team/app.git",
            "https://github.com@evil.example/team/app.git",
            "https://evilgithub.com/team/app.git",
            "ssh://evil.example:22%2F@github.com/team/app.git",
            "ssh://git@github.com/team@[evil.example]/app.git",
            "https://ssh.github.com/team/app.git",
            "https://github.com/app.git",
            "https://github.com/team/tools/app.git",
            "https://github.com/team/../app.git",
            "https://github.com/team/app?x=1",
            "https://github.com/team/a%2Fb",
            "https://github.com",
            "C:/github.com/team/app",
            "/srv/github.com:team/app",
            "../github.com/team/app",
            "file:///srv/team/app.git",
        ] {
            let found = project(HostingService::GitHub, "github.com", url);
            assert_eq!(found, None, "{url}");
        }
    }

    #[test]
    fn the_owner_is_everything_before_the_name() {
        let path = ProjectPath::parse(HostingService::GitLab, "team/tools/app").unwrap();
        assert_eq!((path.owner(), path.name()), ("team/tools", "app"));
    }
}
