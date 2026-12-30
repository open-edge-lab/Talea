//! Ciò che fa l'utente, e ciò che legge.

#![cfg(any(windows, target_os = "macos"))]

use serde_json::json;
use talea_core::ErrorCode;

use super::Scene;

impl Scene {
    /// Ciò che l'utente legge accanto al remoto, come `Main: main`.
    pub(super) async fn left_out(&self) -> Vec<String> {
        let known = self.bench().call("remote.list", json!({})).await;
        let left_out = known["leftOut"].as_array().unwrap().iter();
        let described = left_out.map(|left_out| {
            let why = &left_out["why"];
            let other = why["other"].as_str().or(why["followed"].as_str());
            let reason = match why["kind"].as_str() {
                Some("not_written") => "not written",
                Some("too_long") => "too long",
                _ => "not allowed",
            };
            let (name, other) = (left_out["name"].as_str(), other.unwrap_or(reason));
            let kind = if left_out["isTag"] == true {
                "tag "
            } else {
                ""
            };
            format!("{kind}{}: {other}", name.unwrap())
        });
        described.collect()
    }

    /// Apre un branch del remoto con il nome che si vede.
    pub(super) async fn open(&self, name: &str) {
        let input = json!({ "remote": "origin", "name": name, "localChanges": "put_aside" });
        let opened = self.bench().call("branch.track", input).await;
        assert_eq!(opened["kind"], "done", "{name}");
    }

    pub(super) async fn pull(&self) -> Result<String, ErrorCode> {
        let outcome = self.bench().try_call("pull.merge", json!({})).await?;
        Ok(outcome["kind"].as_str().unwrap().to_owned())
    }

    pub(super) fn tip(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }

    /// Come se Talea fosse stata chiusa e riaperta.
    pub(super) async fn restart(&mut self) {
        self.team.bench.restart().await;
    }
}
