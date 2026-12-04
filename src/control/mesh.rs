use super::CacheAction;
use super::wire::{MAX_MESSAGE, Reply, Request};
use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{path::PathBuf, time::Duration};
use zeroize::Zeroizing;

#[derive(Clone)]
pub(super) struct LocalMesh {
    client: reqwest::Client,
    url: String,
    credential: PathBuf,
}

impl LocalMesh {
    pub(super) fn new(port: u16, credential: PathBuf) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(40))
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()?;
        Ok(Self {
            client,
            url: format!("http://127.0.0.1:{port}/api/runtime"),
            credential,
        })
    }

    pub(super) async fn run(&self, request: Request) -> Result<Reply> {
        self.call(request).await
    }

    pub(super) async fn snapshot(&self) -> Result<serde_json::Value> {
        let reply = self.call(Request::GetConfig).await?;
        ensure!(
            reply.status == 200,
            "could not read local configuration snapshot"
        );
        Ok(reply.body)
    }

    async fn call(&self, request: Request) -> Result<Reply> {
        let token = Zeroizing::new(tokio::fs::read_to_string(&self.credential).await?);
        let request = match request {
            Request::GetConfig => self.client.get(format!("{}/config", self.url)),
            Request::Watch { .. } => anyhow::bail!("watch must be dispatched by Operator"),
            Request::ScanInventory => self.client.post(format!("{}/inventory/scan", self.url)),
            Request::ModelIntent { intent } => self
                .client
                .post(format!("{}/model-intents", self.url))
                .json(&intent),
            Request::KvCache { action } => self.cache_request(action),
            Request::ApplyConfig {
                expected_revision,
                input,
            } => self
                .client
                .put(format!("{}/config", self.url))
                .json(&json!({
                    "expected_revision": expected_revision,
                    "config": input.config,
                    "plugin_command_approvals": input.plugin_command_approvals,
                })),
        };
        let mut response = request.bearer_auth(token.trim()).send().await?;
        let status = response.status().as_u16();
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                chunk.len() <= MAX_MESSAGE - body.len(),
                "Mesh response is too large"
            );
            body.extend_from_slice(&chunk);
        }
        let body = serde_json::from_slice(&body)
            .context("Mesh did not return a configuration response")?;
        Ok(Reply { status, body })
    }

    fn cache_request(&self, action: CacheAction) -> reqwest::RequestBuilder {
        let path = format!("{}/kv-cache", self.url);
        match action {
            CacheAction::Status => self.client.get(path),
            CacheAction::Prune {
                target_bytes,
                model_identity,
            } => self
                .client
                .post(format!("{path}/prune"))
                .json(&json!({ "target_bytes": target_bytes, "model_identity": model_identity })),
            CacheAction::Clear { model_identity } => self
                .client
                .delete(path)
                .json(&json!({ "model_identity": model_identity })),
        }
    }
}
