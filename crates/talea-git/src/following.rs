//! Branch remoto da cui riceve un branch locale, e come unirne le novità.

use talea_core::{AnyBranch, PullWay, ReferenceName, RepositoryLayout};

use crate::error::GitError;
use crate::runner::Git;
use crate::settings::{Setting, read_settings};

/// Da dove riceve un branch locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Followed {
    /// Nome del remoto. Manca se segue un altro branch locale: allora non serve scaricare nulla.
    pub remote: Option<String>,
    /// Il suo nome completo nel remoto, come `refs/heads/main`. Può non essere un branch: chi prova una pull request
    /// con il programma di GitHub segue `refs/pull/12/head`.
    pub reference: String,
    /// Il branch che qui ricorda dove si trovava, come `origin/main`. Può non esistere ancora, o non esistere più.
    pub tracking: AnyBranch,
}

impl Followed {
    /// Come `main`.
    pub fn name(&self) -> &str {
        self.branch_name().unwrap_or(&self.reference)
    }

    /// Niente se nel remoto non è un branch.
    pub(crate) fn branch_name(&self) -> Option<&str> {
        self.reference.strip_prefix(BRANCHES)
    }
}

const BRANCHES: &str = "refs/heads/";

/// Niente se non segue nessun branch.
pub async fn read_followed(
    git: &Git,
    repository: &RepositoryLayout,
    branch: &str,
) -> Result<Option<Followed>, GitError> {
    const COMMAND: &str = "for-each-ref";
    let format = "--format=%(upstream)%00%(upstream:remotename)%00%(upstream:remoteref)";
    let arguments = [format.to_owned(), format!("refs/heads/{branch}")];
    let output = git.reading(repository, COMMAND, arguments);
    let output = output.output().await?;
    let output = String::from_utf8_lossy(&output);
    let fields: Vec<_> = output.trim_end().split('\0').collect();
    let [tracking, remote, name] = fields.as_slice() else {
        // Un branch senza commit git non lo elenca.
        return Ok(followed_in(&read_settings(git, repository).await?, branch));
    };
    Ok(describe(tracking, remote, name))
}

/// `remote` è `.` se il branch seguito è di questo stesso repository.
fn describe(tracking: &str, remote: &str, reference: &str) -> Option<Followed> {
    let reference = reference.to_owned();
    if let Some(local) = tracking.strip_prefix(BRANCHES) {
        let tracking = AnyBranch::Local {
            name: ReferenceName::parse(local)?,
        };
        return Some(Followed {
            remote: None,
            reference,
            tracking,
        });
    }
    let known = tracking.strip_prefix("refs/remotes/")?;
    let own = known
        .strip_prefix(remote)
        .and_then(|rest| rest.strip_prefix('/'));
    let tracking = AnyBranch::Remote {
        remote: ReferenceName::parse(remote)?,
        name: ReferenceName::parse(own?)?,
    };
    Some(Followed {
        remote: Some(remote.to_owned()),
        reference,
        tracking,
    })
}

/// Come [`read_followed`], per un branch che non ha ancora commit: per esempio nel clone di un repository vuoto.
fn followed_in(settings: &[Setting], branch: &str) -> Option<Followed> {
    let last = |name: &str| {
        let key = format!("branch.{branch}.{name}");
        let found = settings.iter().rfind(|setting| setting.key == key);
        found.map(|setting| setting.value.as_str())
    };
    let (remote, merge) = (last("remote")?, last("merge")?);
    let name = merge.strip_prefix(BRANCHES)?;
    describe(&format!("refs/remotes/{remote}/{name}"), remote, merge)
}

/// Come l'utente vuole unire ciò che riceve in un branch, secondo la sua configurazione.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PullSettings {
    pub way: PullWay,
    /// Vero se un rebase deve conservare anche i commit di unione.
    pub keeps_merges: bool,
    /// Vero per creare un commit di unione anche quando al branch basterebbe avanzare.
    pub always_merges: bool,
}

pub async fn read_pull_settings(
    git: &Git,
    repository: &RepositoryLayout,
    branch: &str,
) -> Result<PullSettings, GitError> {
    Ok(settings_in(&read_settings(git, repository).await?, branch))
}

fn settings_in(settings: &[Setting], branch: &str) -> PullSettings {
    let last = |key: &str| {
        let found = settings.iter().rfind(|setting| setting.key == key);
        found.map(|setting| setting.value.to_ascii_lowercase())
    };
    let rebase = last(&format!("branch.{branch}.rebase")).or_else(|| last("pull.rebase"));
    // Senza un valore, `rebase` da solo vuol dire sì.
    let is_no = |value: &str| ["false", "no", "off", "0"].contains(&value);
    let forward = last("pull.ff").or_else(|| last("merge.ff"));
    let way = match (rebase.as_deref(), forward.as_deref()) {
        (Some(rebase), _) if !is_no(rebase) => PullWay::Rebase,
        (_, Some("only")) => PullWay::FastForward,
        _ => PullWay::Merge,
    };
    PullSettings {
        way,
        keeps_merges: rebase.is_some_and(|value| ["merges", "m"].contains(&value.as_str())),
        always_merges: forward.as_deref().is_some_and(is_no),
    }
}

#[cfg(test)]
mod tests {
    use talea_core::PullWay;

    use super::{describe, followed_in, settings_in};
    use crate::settings::Setting;

    fn written(settings: &[(&str, &str)]) -> Vec<Setting> {
        let settings = settings.iter().map(|(key, value)| Setting {
            key: (*key).to_owned(),
            value: (*value).to_owned(),
            is_from_repository: true,
        });
        settings.collect()
    }

    #[test]
    fn the_configuration_chooses_how_to_join() {
        let way = |settings: &[(&str, &str)]| settings_in(&written(settings), "main").way;
        assert_eq!(way(&[]), PullWay::Merge);
        assert_eq!(way(&[("pull.rebase", "true")]), PullWay::Rebase);
        assert_eq!(way(&[("pull.rebase", "merges")]), PullWay::Rebase);
        assert_eq!(way(&[("pull.rebase", "False")]), PullWay::Merge);
        assert_eq!(way(&[("pull.ff", "only")]), PullWay::FastForward);
        let own = [("branch.main.rebase", "false"), ("pull.rebase", "true")];
        assert_eq!(way(&own), PullWay::Merge);
        let other = [("branch.topic.rebase", "true"), ("merge.ff", "only")];
        assert_eq!(way(&other), PullWay::FastForward);
        let both = [("pull.rebase", "true"), ("pull.ff", "only")];
        assert_eq!(way(&both), PullWay::Rebase);
        let keeps = |value| settings_in(&written(&[("pull.rebase", value)]), "main").keeps_merges;
        assert!(keeps("merges") && !keeps("true"));
        let always =
            |settings: &[(&str, &str)]| settings_in(&written(settings), "main").always_merges;
        assert!(always(&[("merge.ff", "false")]) && !always(&[]));
        assert!(!always(&[("merge.ff", "false"), ("pull.ff", "true")]));
    }

    #[test]
    fn a_branch_can_follow_a_remote_or_a_local_one() {
        let followed = |tracking, remote, name| {
            let followed = describe(tracking, remote, name)?;
            let name = followed.name().to_owned();
            Some((followed.remote, name, followed.tracking.full_name()))
        };
        let of_team = "refs/remotes/team/fork/feature/x";
        let expected = Some("team/fork".to_owned());
        let expected = (expected, "feature/x".to_owned(), of_team.to_owned());
        let found = followed(of_team, "team/fork", "refs/heads/feature/x");
        assert_eq!(found, Some(expected));
        let local = followed("refs/heads/main", ".", "refs/heads/main").unwrap();
        assert_eq!(
            local,
            (None, "main".to_owned(), "refs/heads/main".to_owned())
        );
        let request = "refs/pull/12/head";
        let request = describe("refs/remotes/origin/pr/12", "origin", request).unwrap();
        assert_eq!(
            (request.name(), request.branch_name()),
            (request.reference.as_str(), None)
        );
        for (tracking, remote) in [("", ""), ("refs/other/main", "origin")] {
            assert_eq!(followed(tracking, remote, "refs/heads/main"), None);
        }
        let unborn = written(&[
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/main"),
        ]);
        let unborn = followed_in(&unborn, "main").unwrap();
        assert_eq!(unborn.tracking.to_string(), "origin/main");
        assert_eq!(followed_in(&[], "main"), None);
    }
}
