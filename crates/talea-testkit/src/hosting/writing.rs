//! Ciò che si fa alle richieste di un servizio finto: aprirle, rivederle, unirle. Le unioni avvengono davvero nei
//! repository dei progetti.

use serde_json::Value;

use super::{Site, TestObstacle, TestOpinion, TestRequest};

/// Risposta con cui un servizio dice di no.
#[derive(Debug)]
pub struct No {
    pub code: u16,
    pub reason: String,
}

impl No {
    pub fn because(code: u16, reason: &str) -> Self {
        let reason = reason.to_owned();
        Self { code, reason }
    }
}

/// Branch da unire, e dove.
pub struct Proposed<'a> {
    pub source: &'a str,
    pub target: &'a str,
    pub branch: &'a str,
    pub into: &'a str,
}

impl Site {
    /// Apre una richiesta, e ne dice il numero.
    pub(super) fn open_request(
        &mut self,
        author: &str,
        proposed: &Proposed<'_>,
        (title, body, is_draft): (&str, &str, bool),
    ) -> Result<u32, No> {
        let Proposed {
            source,
            target,
            branch,
            into,
        } = *proposed;
        let head = self.tip(source, branch);
        let head = head.ok_or_else(|| No::because(422, "the branch does not exist"))?;
        let base = self.tip(target, into);
        let base = base.ok_or_else(|| No::because(422, "the base does not exist"))?;
        let is_same = |request: &TestRequest| {
            let from = request.fork.as_deref().unwrap_or(target);
            request.is_open && (from, &*request.branch, &*request.into) == (source, branch, into)
        };
        if self.requests_of(target).any(is_same) {
            return Err(No::because(422, "a request already exists for this branch"));
        }
        if head == base {
            return Err(No::because(422, "there are no commits between them"));
        }
        let numbers = self.change_requests.iter().map(|request| request.number);
        let number = numbers.max().unwrap_or_default() + 1;
        let request = TestRequest {
            project: target.to_owned(),
            number,
            title: title.to_owned(),
            body: body.to_owned(),
            author: author.to_owned(),
            branch: branch.to_owned(),
            into: into.to_owned(),
            fork: (source != target).then(|| source.to_owned()),
            is_draft,
            ..TestRequest::default()
        };
        request.keep_head(&self.git);
        self.change_requests.push(request);
        Ok(number)
    }

    pub(super) fn request_mut(
        &mut self,
        project: &str,
        number: u32,
    ) -> Result<&mut TestRequest, No> {
        let mut requests = self.change_requests.iter_mut();
        let found = requests.find(|it| it.project == project && it.number == number);
        found.ok_or_else(|| No::because(404, "Not Found"))
    }

    /// Chiede una revisione. Non succede nulla se qualcuno non è iscritto.
    pub(super) fn ask_reviewers(
        &mut self,
        (project, number): (&str, u32),
        people: &[String],
    ) -> Result<(), No> {
        if people.iter().any(|login| self.people.of(login).is_none()) {
            return Err(No::because(422, "somebody is not a collaborator"));
        }
        let request = self.request_mut(project, number)?;
        for login in people {
            if !request.asked.contains(login) {
                request.asked.push(login.clone());
            }
        }
        Ok(())
    }

    pub(super) fn review_request(
        &mut self,
        (project, number): (&str, u32),
        (reviewer, opinion, text): (&str, TestOpinion, &str),
    ) -> Result<(), No> {
        let request = self.request_mut(project, number)?;
        if request.author == reviewer && opinion != TestOpinion::Commented {
            return Err(No::because(422, "Can not approve your own pull request"));
        }
        request.asked.retain(|login| login != reviewer);
        request.reviews.retain(|(login, ..)| login != reviewer);
        let review = (reviewer.to_owned(), opinion, text.to_owned());
        request.reviews.push(review);
        Ok(())
    }

    /// Vero se l'ultimo commit di una richiesta è quello che ha visto chi chiede qualcosa.
    pub(super) fn is_current(&self, project: &str, number: u32, seen: &Value) -> bool {
        let head = self
            .request(project, number)
            .and_then(|request| request.head(&self.git));
        head.is_some_and(|head| seen.as_str() == Some(&head))
    }

    /// Unisce una richiesta nel suo progetto.
    pub(super) fn merge_request_of(
        &mut self,
        (project, number): (&str, u32),
        seen: &Value,
        is_squashed: bool,
    ) -> Result<(), No> {
        let request = self.request_mut(project, number)?.clone();
        if !self.is_current(project, number, seen) {
            return Err(No::because(409, "the head was modified, review it again"));
        }
        if let Some(obstacle) = request.obstacle {
            let reason = match obstacle {
                TestObstacle::Conflicts => "it has conflicts",
                TestObstacle::ReviewMissing => "one approving review is required",
                TestObstacle::Outdated => "the branch is out of date",
            };
            return Err(No::because(405, reason));
        }
        if request.is_draft || !request.is_open {
            return Err(No::because(405, "it is not ready"));
        }
        let (Some(head), Some(base)) = (request.head(&self.git), self.tip(project, &request.into))
        else {
            return Err(No::because(405, "a branch is missing"));
        };
        let repository = format!("{project}.git");
        let git = |arguments: &[&str]| self.git.git(&repository, arguments);
        let common = git(&["merge-base", &base, &head]);
        // Lo stage può contenere ancora l'ultimo commit creato.
        git(&["read-tree", "--empty"]);
        git(&[
            "read-tree",
            "-i",
            "-m",
            "--aggressive",
            &common,
            &base,
            &head,
        ]);
        let tree = git(&["write-tree"]);
        let message = format!("Merge request {number}");
        let identity = [
            "-c",
            "user.name=Service",
            "-c",
            "user.email=service@example.com",
        ];
        let mut arguments = identity.to_vec();
        arguments.extend(["commit-tree", &tree, "-m", &message, "-p", &base]);
        if !is_squashed {
            arguments.extend(["-p", &head]);
        }
        let merged = git(&arguments);
        git(&[
            "update-ref",
            &format!("refs/heads/{}", request.into),
            &merged,
        ]);
        self.request_mut(project, number)?.is_open = false;
        Ok(())
    }
}
