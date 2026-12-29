//! Più Talea aperte insieme, permessi che scadono, computer senza portachiavi.

use std::sync::Arc;

use talea_core::{AccountState, ErrorCode, HostingService, ServerAddress};
use talea_hosting::{HostingSite, ReadViewer};
use talea_testkit::{HostingKind, HostingServer};
use tempfile::TempDir;

use super::{Accounts, HostingServices, PictureShelf, SignInOutcome, Vault};
use crate::settings::Settings;

/// Un computer con due servizi finti e un portachiavi.
struct Computer {
    github: HostingServer,
    gitlab: HostingServer,
    vault: Vault,
    folder: TempDir,
}

impl Computer {
    fn new(vault: Vault) -> Self {
        let github = HostingServer::start(HostingKind::GitHub);
        let gitlab = HostingServer::start(HostingKind::GitLab);
        for server in [&github, &gitlab] {
            server.add_person("giulia", "Giulia Ferri");
        }
        Self {
            github,
            gitlab,
            vault,
            folder: tempfile::tempdir().unwrap(),
        }
    }

    /// Un'altra Talea: condivide solo il portachiavi e le preferenze.
    fn talea(&self) -> Arc<Accounts> {
        let services = HostingServices::at((self.github.address(), self.gitlab.address()));
        let settings = Settings::in_folder(self.folder.path().to_owned());
        Arc::new(Accounts::new(
            services.unwrap(),
            self.vault.clone(),
            settings,
            PictureShelf::new(None),
        ))
    }

    fn server(&self, service: HostingService) -> &HostingServer {
        match service {
            HostingService::GitHub => &self.github,
            HostingService::GitLab => &self.gitlab,
        }
    }

    async fn sign_in(&self, talea: &Accounts, service: HostingService) -> SignInOutcome {
        let offer = talea.offer(service).await.unwrap();
        self.server(service).confirm(&offer.code, "giulia");
        talea.await_answer(&offer.code).await.unwrap()
    }
}

const BOTH: [HostingService; 2] = [HostingService::GitHub, HostingService::GitLab];

fn address(server: &HostingServer) -> ServerAddress {
    ServerAddress::parse(server.address()).unwrap()
}

async fn states(talea: &Accounts) -> Vec<AccountState> {
    let accounts = talea.list().await.unwrap();
    accounts.iter().map(|account| account.state).collect()
}

#[tokio::test]
async fn every_talea_on_the_computer_sees_the_same_accounts() {
    let computer = Computer::new(Vault::forgetful());
    let (first, second) = (computer.talea(), computer.talea());
    for service in BOTH {
        let outcome = computer.sign_in(&first, service).await;
        assert!(matches!(outcome, SignInOutcome::Connected { .. }));
    }
    assert_eq!(states(&second).await, [AccountState::Valid; 2]);
    let server = address(&computer.gitlab);
    let person = second.call(&server, &ReadViewer).await.unwrap();
    assert_eq!(person.login, "giulia");
    second.disconnect(server.clone()).await.unwrap();
    assert_eq!(states(&first).await, [AccountState::Valid]);
    let error = first.call(&server, &ReadViewer).await.unwrap_err();
    assert_eq!(error.code, ErrorCode::AccountNotConnected);
}

/// Il permesso di GitHub si può rinnovare una volta sola: se lo facessero tutte e due, una lo perderebbe.
#[tokio::test]
async fn an_access_is_renewed_only_once() {
    let computer = Computer::new(Vault::forgetful());
    for service in BOTH {
        let server = computer.server(service);
        // Già da rinnovare appena dato.
        server.give_tokens_lasting(1);
        let taleas = [computer.talea(), computer.talea()];
        computer.sign_in(&taleas[0], service).await;
        assert_eq!(server.given_tokens(), 1);
        server.give_tokens_lasting(7200);
        let place = address(server);
        let ask = |talea: usize| taleas[talea].call(&place, &ReadViewer);
        let answers = tokio::join!(ask(0), ask(1), ask(0), ask(1));
        for answer in [answers.0, answers.1, answers.2, answers.3] {
            assert_eq!(answer.unwrap().login, "giulia");
        }
        assert_eq!(server.given_tokens(), 2, "{service:?}");
    }
}

/// Chi ha chiesto il rinnovo può andarsene: il permesso nuovo va conservato lo stesso, perché il vecchio non vale più.
#[tokio::test]
async fn a_renewed_access_is_kept_even_if_nobody_waits_for_it() {
    let computer = Computer::new(Vault::forgetful());
    let talea = computer.talea();
    let server = &computer.github;
    server.give_tokens_lasting(1);
    computer.sign_in(&talea, HostingService::GitHub).await;
    server.give_tokens_lasting(7200);
    let place = address(server);
    let mut leaving = Box::pin(talea.call(&place, &ReadViewer));
    while server.given_tokens() == 1 {
        let step = std::time::Duration::from_micros(200);
        let _ = tokio::time::timeout(step, &mut leaving).await;
    }
    drop(leaving);
    let person = computer.talea().call(&place, &ReadViewer).await;
    assert_eq!(person.unwrap().login, "giulia");
    assert_eq!(server.given_tokens(), 2);
}

/// Il server può non accettarlo più anche prima della scadenza, per esempio se l'ha rinnovato un altro computer.
#[tokio::test]
async fn an_access_refused_before_its_time_is_renewed() {
    let computer = Computer::new(Vault::forgetful());
    let talea = computer.talea();
    for service in BOTH {
        computer.sign_in(&talea, service).await;
        let server = computer.server(service);
        server.expire_tokens();
        let person = talea.call(&address(server), &ReadViewer).await;
        assert_eq!(person.unwrap().login, "giulia");
        assert_eq!(server.given_tokens(), 2);
    }
    assert_eq!(states(&talea).await, [AccountState::Valid; 2]);
}

#[tokio::test]
async fn a_permission_taken_away_on_the_site_is_noticed() {
    let computer = Computer::new(Vault::forgetful());
    let talea = computer.talea();
    let server = &computer.github;
    computer.sign_in(&talea, HostingService::GitHub).await;
    server.forget_everyone();
    let place = address(server);
    let error = talea.call(&place, &ReadViewer).await.unwrap_err();
    assert_eq!(error.code, ErrorCode::AccountNotAccepted);
    assert_eq!(states(&talea).await, [AccountState::NotAccepted]);
    assert_eq!(talea.servers().await, Vec::<ServerAddress>::new());
    // Collegandolo di nuovo torna come prima.
    computer.sign_in(&talea, HostingService::GitHub).await;
    assert_eq!(states(&talea).await, [AccountState::Valid]);
    assert_eq!(talea.servers().await, [place]);
}

/// Un token personale non si rinnova, e può essere rimesso uguale a prima.
#[tokio::test]
async fn a_personal_token_can_be_given_again() {
    let computer = Computer::new(Vault::forgetful());
    let talea = computer.talea();
    let server = &computer.gitlab;
    let site = HostingSite {
        service: HostingService::GitLab,
        server: address(server),
    };
    let token = talea_core::SecretText::new(server.give_personal_token("giulia"));
    let access = talea_hosting::Access::personal(token.clone());
    let account = talea.connect(&site, access.clone()).await.unwrap();
    assert_eq!(account.state, AccountState::Valid);
    talea.is_no_longer_accepted(&token);
    assert_eq!(states(&talea).await, [AccountState::NotAccepted]);
    let account = talea.connect(&site, access).await.unwrap();
    assert_eq!(account.state, AccountState::Valid);
}

/// Senza un portachiavi il permesso vale finché Talea resta aperta, e lo si sa.
#[tokio::test]
async fn without_a_keychain_an_account_lasts_until_talea_closes() {
    let computer = Computer::new(Vault::Missing);
    let talea = computer.talea();
    let server = &computer.github;
    server.give_tokens_lasting(1);
    let outcome = computer.sign_in(&talea, HostingService::GitHub).await;
    let SignInOutcome::Connected { account } = outcome else {
        panic!("the code was confirmed");
    };
    assert_eq!(account.state, AccountState::UntilClosed);
    server.give_tokens_lasting(7200);
    // Si rinnova anche così.
    let person = talea.call(&address(server), &ReadViewer).await;
    assert_eq!(person.unwrap().login, "giulia");
    assert_eq!(states(&talea).await, [AccountState::UntilClosed]);
    // Riaprendo Talea si sa ancora di chi era, ma bisogna ricollegarlo.
    assert_eq!(states(&computer.talea()).await, [AccountState::NotAccepted]);
}

/// Chi si scollega mentre arriva un permesso nuovo non deve ritrovarlo nel portachiavi. E Talea non si chiude prima di
/// averlo conservato.
#[tokio::test]
async fn an_account_that_leaves_during_a_renewal_is_gone() {
    let computer = Computer::new(Vault::forgetful());
    let Vault::Memory(vault) = &computer.vault else {
        panic!("a keychain of the test");
    };
    let server = &computer.github;
    let place = address(server);
    for is_leaving in [true, false] {
        let talea = computer.talea();
        server.give_tokens_lasting(1);
        computer.sign_in(&talea, HostingService::GitHub).await;
        server.give_tokens_lasting(7200);
        let given = server.given_tokens();
        let mut calling = Box::pin(talea.call(&place, &ReadViewer));
        while server.given_tokens() == given {
            let step = std::time::Duration::from_micros(200);
            let _ = tokio::time::timeout(step, &mut calling).await;
        }
        drop(calling);
        if is_leaving {
            talea.disconnect(place.clone()).await.unwrap();
            assert!(vault.secrets().is_empty());
        } else {
            talea.finish_renewals().await;
            let person = computer.talea().call(&place, &ReadViewer).await;
            assert_eq!(person.unwrap().login, "giulia");
        }
        assert_eq!(server.given_tokens(), given + 1);
    }
}

/// Se il portachiavi non si lascia cambiare lo si dice, e il permesso di una persona non diventa mai quello di un'altra.
#[tokio::test]
async fn a_locked_keychain_never_mixes_two_people() {
    let computer = Computer::new(Vault::forgetful());
    let Vault::Memory(vault) = &computer.vault else {
        panic!("a keychain of the test");
    };
    let talea = computer.talea();
    let server = &computer.gitlab;
    let place = address(server);
    computer.sign_in(&talea, HostingService::GitLab).await;
    vault.set_locked(true);
    let refused = talea.disconnect(place.clone()).await.unwrap_err();
    assert_eq!(refused.code, ErrorCode::KeychainUnavailable);
    assert_eq!(talea.list().await.unwrap().len(), 1);

    server.add_person("bruno", "Bruno Conti");
    let site = HostingSite {
        service: HostingService::GitLab,
        server: place.clone(),
    };
    let token = talea_core::SecretText::new(server.give_personal_token("bruno"));
    let access = talea_hosting::Access::personal(token);
    let account = talea.connect(&site, access).await.unwrap();
    assert_eq!(account.state, AccountState::UntilClosed);
    let person = talea.call(&place, &ReadViewer).await.unwrap();
    assert_eq!(person.login, "bruno");
    // Riaprendo Talea il portachiavi risponde: contiene ancora il permesso di Giulia, e ora l'account è di Bruno.
    vault.set_locked(false);
    let next = computer.talea();
    assert_eq!(states(&next).await, [AccountState::NotAccepted]);
    let error = next.call(&place, &ReadViewer).await.unwrap_err();
    assert_eq!(error.code, ErrorCode::AccountNotAccepted);
}

/// Il permesso non è scritto da nessuna parte, tranne che nel portachiavi.
#[tokio::test]
async fn nothing_but_the_keychain_knows_the_access() {
    let computer = Computer::new(Vault::forgetful());
    let talea = computer.talea();
    for service in BOTH {
        computer.sign_in(&talea, service).await;
    }
    let mut files = 0;
    for file in computer.folder.path().read_dir().unwrap().flatten() {
        let written = std::fs::read_to_string(file.path()).unwrap();
        assert!(!written.contains("access-") && !written.contains("renewal-"));
        files += 1;
    }
    assert!(files > 0);
    let Vault::Memory(vault) = &computer.vault else {
        panic!("a keychain of the test");
    };
    assert_eq!(vault.secrets().len(), 2);
    let printed = format!("{talea:?} {vault:?}");
    assert!(!printed.contains("access-") && !printed.contains("renewal-"));
}
