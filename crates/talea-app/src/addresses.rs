//! Indirizzi di remoti che l'utente scrive in Talea: ciò che può partire da lì lo ha scelto lui.

use std::path::Path;

use talea_core::{
    OperationError, Program, ReferenceName, RemoteAddress, RepositoryId, WrittenAccount,
};
use talea_git::AccountPlace;

use crate::network::Account;
use crate::settings::Approvals;
use crate::state::AppState;

/// Prepara un indirizzo prima di scriverlo nella configurazione. La password non ci finisce: la ricorda Talea, e quando
/// git la vuole gliela dà, come se l'utente avesse risposto a una domanda.
///
/// `from` è da dove parte un percorso relativo.
pub async fn accept(
    state: &AppState,
    address: RemoteAddress,
    from: &Path,
) -> Result<RemoteAddress, OperationError> {
    let access = state.folder_access();
    access.check_address(address.as_str(), from).await?;
    if !state.can_answer_git() {
        // Senza un modo di dargliela, resta dove git la trova da sé.
        return Ok(address);
    }
    let (address, account) = address.without_password();
    if let Some(account) = account {
        let WrittenAccount {
            protocol,
            host,
            user,
            password,
        } = account;
        if let Some(place) = AccountPlace::new(&protocol, &host, None) {
            let account = Account { user, password };
            state.known_accounts().remember(place, account);
        }
    }
    Ok(address)
}

/// Approva l'indirizzo di un remoto che l'utente ha appena scritto: se è una cartella, inviando partono i suoi hook. Da
/// chiamare quando nessuno tiene il turno per modificare il repository.
pub async fn approve(
    state: &AppState,
    id: &RepositoryId,
    remote: &ReferenceName,
    address: &RemoteAddress,
) -> Result<(), OperationError> {
    let origin = format!("remote.{remote}.url");
    let is_written =
        |program: &Program| program.origin == origin && program.command == address.as_str();
    approve_those(state, id, is_written).await
}

/// Ciò che un remoto può avviare, prima di cambiargli nome.
#[derive(Debug)]
pub struct Renaming {
    prefixes: [String; 2],
    known: Vec<Program>,
}

impl Renaming {
    pub async fn prepare(
        state: &AppState,
        id: &RepositoryId,
        from: &ReferenceName,
        to: &ReferenceName,
    ) -> Result<Self, OperationError> {
        let repository = state.repository(id).await?;
        let known = state.programs(&repository).await?;
        let prefixes = [from, to].map(|name| format!("remote.{name}."));
        Ok(Self { prefixes, known })
    }

    /// Le impostazioni sono quelle di prima, che l'utente ha già approvato: è cambiato solo come si chiamano.
    pub async fn approve(self, state: &AppState, id: &RepositoryId) -> Result<(), OperationError> {
        let [from, to] = &self.prefixes;
        let is_known = |program: &Program| {
            let Some(name) = program.origin.strip_prefix(to) else {
                return false;
            };
            let mut known = self.known.iter();
            known.any(|known| {
                known.origin.strip_prefix(from) == Some(name) && known.command == program.command
            })
        };
        approve_those(state, id, is_known).await
    }
}

async fn approve_those(
    state: &AppState,
    id: &RepositoryId,
    is_approved: impl Fn(&Program) -> bool,
) -> Result<(), OperationError> {
    let repository = state.repository(id).await?;
    let mut programs = state.programs(&repository).await?;
    programs.retain(is_approved);
    let approvals = Approvals::needed_for(&programs);
    if approvals.is_empty() {
        return Ok(());
    }
    state.settings().trust(repository.layout(), approvals).await
}
