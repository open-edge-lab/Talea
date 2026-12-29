//! Modifiche ai remoti di un repository, e al branch che un branch locale segue. Nel remoto non cambia nulla.

use talea_core::{AnyBranch, ErrorCode, OperationError, ReferenceName, RemoteAddress};
use talea_git::{
    GitError, NamedReference, SettingsChange, read_local_settings, read_remote_branches,
    read_remotes,
};

use super::ChangeTurn;
use crate::undo::{Inverse, RemoteInverse, UndoLabel, UndoStep};

pub async fn add_remote(
    turn: &ChangeTurn,
    name: &ReferenceName,
    address: &RemoteAddress,
) -> Result<(), OperationError> {
    refuse_taken(turn, name).await?;
    let work = talea_git::add_remote(turn.git(), turn.layout(), name, address);
    let added = change_settings(turn, work).await?;
    let label = UndoLabel::RemoteAdded {
        name: name.to_string(),
    };
    let name = name.clone();
    record(turn, label, RemoteInverse::Remove { name, added });
    Ok(())
}

pub async fn rename_remote(
    turn: &ChangeTurn,
    name: &ReferenceName,
    new_name: &ReferenceName,
) -> Result<(), OperationError> {
    refuse_taken(turn, new_name).await?;
    let work = talea_git::rename_remote(turn.git(), turn.layout(), name, new_name);
    change_settings(turn, work).await?;
    let label = UndoLabel::RemoteRenamed {
        from: name.to_string(),
        to: new_name.to_string(),
    };
    let back = RemoteInverse::Rename {
        from: new_name.clone(),
        to: name.clone(),
    };
    record(turn, label, back);
    Ok(())
}

pub async fn change_remote_url(
    turn: &ChangeTurn,
    name: &ReferenceName,
    address: &RemoteAddress,
) -> Result<(), OperationError> {
    let work = talea_git::change_remote_url(turn.git(), turn.layout(), name, address);
    let change = change_settings(turn, work).await?;
    let label = UndoLabel::RemoteMoved {
        name: name.to_string(),
    };
    record(turn, label, RemoteInverse::Settings(change));
    Ok(())
}

pub async fn remove_remote(turn: &ChangeTurn, name: &ReferenceName) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let known = read_remote_branches(git.reader(), layout, name).await?;
    let work = talea_git::remove_remote(git, layout, name);
    let removed = change_settings(turn, work).await?;
    let left = read_remote_branches(git.reader(), layout, name).await?;
    let label = UndoLabel::RemoteRemoved {
        name: name.to_string(),
    };
    let branches = known.missing_from(&left);
    record(turn, label, RemoteInverse::Restore { removed, branches });
    Ok(())
}

pub async fn follow_branch(
    turn: &ChangeTurn,
    branch: &ReferenceName,
    followed: Option<&AnyBranch>,
) -> Result<(), OperationError> {
    let work = talea_git::follow_branch(turn.git(), turn.layout(), branch, followed);
    let change = change_settings(turn, work).await?;
    let label = UndoLabel::Followed {
        name: branch.to_string(),
    };
    record(turn, label, RemoteInverse::Settings(change));
    Ok(())
}

fn record(turn: &ChangeTurn, label: UndoLabel, back: RemoteInverse) {
    let step = UndoStep::new(label, vec![Inverse::Remote(back)]);
    turn.journal().record(step);
}

/// Esegue `work` e dice quali impostazioni ha cambiato. Se non riesce, rimette quelle che ha fatto in tempo a cambiare.
async fn change_settings(
    turn: &ChangeTurn,
    work: impl Future<Output = Result<(), GitError>>,
) -> Result<SettingsChange, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let before = read_local_settings(git.reader(), layout).await?;
    let outcome = work.await;
    let after = read_local_settings(git.reader(), layout).await?;
    let change = SettingsChange::between(before, after);
    if let Err(error) = outcome {
        if let Err(problem) = change.take_back(git, layout).await {
            tracing::error!(%problem, "some settings were left as a failed command wrote them");
        }
        return Err(error.into());
    }
    Ok(change)
}

/// Rifiuta un nome con cui i branch di due remoti si confonderebbero: `team` e `team/fork`, o `Origin` e `origin` dove
/// i file non distinguono le maiuscole.
async fn refuse_taken(turn: &ChangeTurn, name: &ReferenceName) -> Result<(), OperationError> {
    let remotes = read_remotes(turn.git().reader(), turn.layout()).await?;
    let folder = |name: &str| format!("{}/", name.to_lowercase());
    let wanted = folder(name.as_str());
    let is_taken = remotes.all.iter().any(|remote| {
        let known = folder(&remote.name);
        known.starts_with(&wanted) || wanted.starts_with(&known)
    });
    if is_taken {
        let name = name.to_string();
        return Err(GitError::NameTaken { name }.into());
    }
    Ok(())
}

/// Nome completo di un branch di un remoto, se è proprio quello che vede l'utente. Dove il disco non distingue le
/// maiuscole un altro può averne preso il posto, finché non si scarica di nuovo.
pub async fn find_followed(
    turn: &ChangeTurn,
    branch: &AnyBranch,
) -> Result<String, OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let name = branch.full_name();
    let (seen, found) = tokio::try_join!(
        NamedReference::read_listed(git, layout, name.clone()),
        NamedReference::read(git, layout, name.clone()),
    )?;
    if seen != found {
        let detail = format!("another branch has taken the place of {branch}");
        return Err(OperationError::new(ErrorCode::FilesChanged, detail));
    }
    Ok(name)
}
