//! I servizi in cui si entra con un codice, e con che nome Talea si presenta.

use talea_core::{HostingService, ServerAddress, product};
use talea_hosting::HostingSite;

/// Servizi che conoscono Talea. Con gli altri serve un token creato a mano.
#[derive(Debug, Clone)]
pub struct HostingServices {
    known: Vec<KnownService>,
    /// Vero se sono finti: allora non si toccano neppure il portachiavi e il browser di chi esegue le prove.
    are_fake: bool,
}

#[derive(Debug, Clone)]
struct KnownService {
    site: HostingSite,
    /// Identificativo di Talea in quel servizio.
    app: String,
}

/// Indirizzi di due servizi finti, separati da una virgola: prima GitHub, poi GitLab.
#[cfg(debug_assertions)]
const TEST_VARIABLE: &str = "TALEA_TEST_SERVICES";

impl HostingServices {
    /// `github.com` e `gitlab.com`. Un programma di prova può averne due finti: quello definitivo no, o basterebbe una
    /// variabile per mandare altrove chi vuole accedere.
    pub fn public() -> Self {
        #[cfg(debug_assertions)]
        if let Some(services) = std::env::var(TEST_VARIABLE)
            .ok()
            .and_then(|addresses| Self::at(addresses.split_once(',')?))
        {
            return services;
        }
        let services = [
            (HostingService::GitHub, product::GITHUB_APP),
            (HostingService::GitLab, product::GITLAB_APP),
        ];
        let known = services.into_iter().filter_map(|(service, app)| {
            Some(KnownService {
                site: HostingSite::public(service)?,
                app: app.to_owned(),
            })
        });
        Self {
            known: known.collect(),
            are_fake: false,
        }
    }

    pub fn are_fake(&self) -> bool {
        self.are_fake
    }

    /// Due servizi finti, per le prove.
    #[cfg(any(test, debug_assertions))]
    pub fn at((github, gitlab): (&str, &str)) -> Option<Self> {
        let known = |service, address| {
            Some(KnownService {
                site: HostingSite {
                    service,
                    server: ServerAddress::parse(address)?,
                },
                app: "talea-test".to_owned(),
            })
        };
        Some(Self {
            known: vec![
                known(HostingService::GitHub, github)?,
                known(HostingService::GitLab, gitlab)?,
            ],
            are_fake: true,
        })
    }

    /// Dove si entra con un codice.
    pub fn of(&self, service: HostingService) -> Option<&HostingSite> {
        let mut known = self.known.iter();
        known
            .find(|known| known.site.service == service)
            .map(|known| &known.site)
    }

    /// Con che nome presentarsi. Niente se quel servizio non conosce Talea.
    pub fn app_at(&self, site: &HostingSite) -> Option<&str> {
        let mut known = self.known.iter();
        let found = known.find(|known| known.site == *site)?;
        Some(found.app.as_str()).filter(|app| !app.is_empty())
    }

    /// Servizio che risponde su un server, se è uno di questi.
    pub fn at_server(&self, server: &ServerAddress) -> Option<&HostingSite> {
        let mut known = self.known.iter();
        known
            .find(|known| known.site.server == *server)
            .map(|known| &known.site)
    }

    pub fn sites(&self) -> impl Iterator<Item = &HostingSite> {
        self.known.iter().map(|known| &known.site)
    }
}
