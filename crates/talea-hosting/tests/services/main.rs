//! Prove con due servizi finti, che si comportano come GitHub e GitLab.

// Anche le funzioni di appoggio fanno parte del test: se falliscono deve fallire.
#![allow(clippy::panic, clippy::unwrap_used)]

mod change_requests;
mod conversation;
mod pictures;
mod projects;
mod sign_in;
mod writing_requests;

use std::time::Duration;

use talea_core::{HostingService, SecretText, ServerAddress};
use talea_hosting::{HostingSite, HttpClient, Pictures, Talk};
use talea_testkit::{HostingKind, HostingServer};

/// Nome di Talea nei servizi finti.
const APP: &str = "talea-test";

/// Un servizio finto, e chi ci parla.
struct Bench {
    server: HostingServer,
    site: HostingSite,
    http: HttpClient,
    pictures: Pictures,
}

impl Bench {
    fn of(service: HostingService) -> Self {
        let server = HostingServer::start(match service {
            HostingService::GitHub => HostingKind::GitHub,
            HostingService::GitLab => HostingKind::GitLab,
        });
        server.add_person("giulia", "Giulia Ferri");
        Self {
            site: HostingSite {
                service,
                server: ServerAddress::parse(server.address()).unwrap(),
            },
            server,
            http: HttpClient::new()
                .unwrap()
                // Con il computer occupato anche un servizio finto risponde tardi.
                .waiting_at_most(Duration::from_secs(30)),
            pictures: Pictures::default(),
        }
    }

    fn both() -> [Self; 2] {
        [HostingService::GitHub, HostingService::GitLab].map(Self::of)
    }

    fn talk<'a>(&'a self, token: &'a SecretText) -> Talk<'a> {
        Talk {
            http: &self.http,
            site: &self.site,
            token,
            pictures: &self.pictures,
        }
    }
}
