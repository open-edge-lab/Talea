//! Dove si trova ciò che serve, in un servizio.

use talea_core::{HostingService, ProjectPath, ServerAddress};

/// Un servizio su un server. Ogni indirizzo che Talea contatta, o apre nel browser, nasce qui.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HostingSite {
    pub service: HostingService,
    pub server: ServerAddress,
}

/// L'unico GitHub che risponde ai programmi da un altro server.
const PUBLIC_GITHUB: &str = "https://github.com";

impl HostingSite {
    /// Quello che tutti conoscono: `github.com`, `gitlab.com`.
    pub fn public(service: HostingService) -> Option<Self> {
        let server = match service {
            HostingService::GitHub => PUBLIC_GITHUB,
            HostingService::GitLab => "https://gitlab.com",
        };
        let server = ServerAddress::parse(server)?;
        Some(Self { service, server })
    }

    pub(crate) fn questions(&self) -> String {
        match self.service {
            HostingService::GitHub if self.server.as_str() == PUBLIC_GITHUB => {
                "https://api.github.com/graphql".to_owned()
            }
            _ => format!("{}/api/graphql", self.server),
        }
    }

    /// Da dove cominciano gli indirizzi in REST.
    pub(crate) fn rest(&self) -> String {
        match self.service {
            HostingService::GitHub if self.server.as_str() == PUBLIC_GITHUB => {
                "https://api.github.com".to_owned()
            }
            HostingService::GitHub => format!("{}/api/v3", self.server),
            HostingService::GitLab => format!("{}/api/v4", self.server),
        }
    }

    pub(crate) fn sign_in_codes(&self) -> String {
        match self.service {
            HostingService::GitHub => format!("{}/login/device/code", self.server),
            HostingService::GitLab => format!("{}/oauth/authorize_device", self.server),
        }
    }

    pub(crate) fn tokens(&self) -> String {
        match self.service {
            HostingService::GitHub => format!("{}/login/oauth/access_token", self.server),
            HostingService::GitLab => format!("{}/oauth/token", self.server),
        }
    }

    /// Da dove si clona un progetto.
    pub fn clone_address(&self, project: &ProjectPath) -> String {
        format!("{}/{project}.git", self.server)
    }

    /// Pagina di una richiesta di unione.
    pub fn request_page(&self, project: &ProjectPath, number: u32) -> String {
        match self.service {
            HostingService::GitHub => format!("{}/{project}/pull/{number}", self.server),
            HostingService::GitLab => {
                format!("{}/{project}/-/merge_requests/{number}", self.server)
            }
        }
    }

    /// Pagina con ciò che l'utente ha permesso a Talea, dove si toglie o si chiede a un'organizzazione. `app` è
    /// l'identificativo di Talea in quel servizio.
    pub fn permissions_page(&self, app: &str) -> String {
        match self.service {
            HostingService::GitHub => {
                format!("{}/settings/connections/applications/{app}", self.server)
            }
            HostingService::GitLab => format!("{}/-/user_settings/applications", self.server),
        }
    }
}

#[cfg(test)]
mod tests {
    use talea_core::{HostingService, ProjectPath, ServerAddress};

    use super::HostingSite;

    #[test]
    fn github_answers_programs_from_another_server() {
        let public = HostingSite::public(HostingService::GitHub).unwrap();
        assert_eq!(public.questions(), "https://api.github.com/graphql");
        let own = HostingSite {
            server: ServerAddress::parse("https://git.example.com").unwrap(),
            ..public
        };
        assert_eq!(own.questions(), "https://git.example.com/api/graphql");
    }

    #[test]
    fn each_service_has_its_own_pages() {
        let project = ProjectPath::parse(HostingService::GitLab, "team/app").unwrap();
        let page = |service| {
            let site = HostingSite::public(service).unwrap();
            site.request_page(&project, 12)
        };
        assert_eq!(
            page(HostingService::GitHub),
            "https://github.com/team/app/pull/12"
        );
        assert_eq!(
            page(HostingService::GitLab),
            "https://gitlab.com/team/app/-/merge_requests/12"
        );
    }
}
