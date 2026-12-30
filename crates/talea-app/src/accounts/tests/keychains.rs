//! Che cosa resta nel portachiavi, e che cosa succede quando manca o non si lascia cambiare.

use talea_core::{AccountState, ErrorCode, HostingService};
use talea_hosting::{HostingSite, ReadViewer};

use super::{BOTH, Computer, address, states};
use crate::accounts::{SignInOutcome, Vault};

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

/// Se il portachiavi non si lascia cambiare lo si dice, e il permesso di una persona non diventa mai quello di
/// un'altra.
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
    // Finché è bloccato non si sa se ne contiene anche uno più vecchio di Bruno.
    let refused = talea.disconnect(place.clone()).await.unwrap_err();
    assert_eq!(refused.code, ErrorCode::KeychainUnavailable);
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

/// Un permesso di cui nessuno sa nulla non resta nel portachiavi, e finché ce n'è uno l'account non sparisce
/// dall'elenco.
#[tokio::test]
async fn no_access_is_left_where_nobody_looks() {
    let computer = Computer::new(Vault::forgetful());
    let Vault::Memory(vault) = &computer.vault else {
        panic!("a keychain of the test");
    };
    let talea = computer.talea();
    let server = &computer.github;
    // Le preferenze non si possono scrivere.
    let turn = computer.folder.path().join("settings.lock");
    std::fs::create_dir(&turn).unwrap();
    let offer = talea.offer(HostingService::GitHub).await.unwrap();
    server.confirm(&offer.code, "giulia");
    talea.await_answer(&offer.code).await.unwrap_err();
    assert!(vault.secrets().is_empty());
    std::fs::remove_dir(&turn).unwrap();

    computer.sign_in(&talea, HostingService::GitHub).await;
    vault.set_read_only(true);
    // Il permesso nuovo resta solo in memoria: nel portachiavi c'è ancora il primo.
    computer.sign_in(&talea, HostingService::GitHub).await;
    assert_eq!(states(&talea).await, [AccountState::UntilClosed]);
    let refused = talea.disconnect(address(server)).await.unwrap_err();
    assert_eq!(refused.code, ErrorCode::KeychainUnavailable);
    assert_eq!(talea.list().await.unwrap().len(), 1);
    vault.set_read_only(false);
    talea.disconnect(address(server)).await.unwrap();
    assert!(vault.secrets().is_empty());
}
