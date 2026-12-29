//! Che cosa chiede `git` a un server.

use std::path::Path;

use crate::http::Request;

#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    pub repository: &'a str,
    /// `upload-pack` per ricevere, `receive-pack` per inviare.
    pub service: &'a str,
    pub is_list: bool,
}

impl<'a> Asked<'a> {
    pub fn by(request: &'a Request) -> Option<Self> {
        let path = request.path.strip_prefix('/')?;
        let is_list = path.contains("/info/refs?service=git-");
        let (repository, service) = path
            .split_once("/info/refs?service=git-")
            .or_else(|| path.rsplit_once("/git-"))?;
        let is_service = ["upload-pack", "receive-pack"].contains(&service);
        let is_plain = !repository.contains("..") && !Path::new(repository).is_absolute();
        (is_service && is_plain).then_some(Self {
            repository,
            service,
            is_list,
        })
    }

    pub fn content_type(self) -> String {
        let end = if self.is_list {
            "advertisement"
        } else {
            "result"
        };
        format!(
            "Content-Type: application/x-git-{}-{end}\r\nCache-Control: no-cache\r\n",
            self.service
        )
    }
}
