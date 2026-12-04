use super::{
    CONNECTION_TIMEOUT, REQUEST_TIMEOUT, authenticate, certificate, mesh::LocalMesh, wire,
};
use anyhow::{Context, Result};
use iroh::{Endpoint, endpoint::Incoming};
use mesh_llm_identity::{OwnerKeypair, TrustStore};
use std::sync::Arc;
use tokio::{sync::Semaphore, task::JoinSet};

pub(super) async fn serve(
    endpoint: Endpoint,
    owner: OwnerKeypair,
    trust: TrustStore,
    host: LocalMesh,
) -> Result<()> {
    let permits = Arc::new(Semaphore::new(32));
    let owner = Arc::new(owner);
    let trust = Arc::new(trust);
    let mut workers = JoinSet::new();
    loop {
        tokio::select! {
            incoming = endpoint.accept() => {
                let Some(incoming) = incoming else { return Ok(()); };
                let Ok(permit) = permits.clone().try_acquire_owned() else {
                    incoming.refuse();
                    continue;
                };
                let (owner, trust, host, id) = (owner.clone(), trust.clone(), host.clone(), endpoint.id());
                workers.spawn(async move {
                    let _permit = permit;
                    if let Err(error) = handle(incoming, id, &owner, &trust, &host).await {
                        tracing::debug!(%error, "Operator request ended");
                    }
                });
            }
            _ = workers.join_next(), if !workers.is_empty() => {}
        }
    }
}

async fn handle(
    incoming: Incoming,
    local_id: iroh::EndpointId,
    owner: &OwnerKeypair,
    trust: &TrustStore,
    host: &LocalMesh,
) -> Result<()> {
    let (_connection, mut send, mut recv) = tokio::time::timeout(CONNECTION_TIMEOUT, async {
        let connection = incoming.accept()?.await?;
        let (mut send, mut recv) = connection.accept_bi().await?;
        authenticate(&connection, &mut recv, owner, trust).await?;
        wire::write(
            &mut send,
            &certificate(owner, local_id)?,
            wire::MAX_CERTIFICATE,
        )
        .await?;
        Ok::<_, anyhow::Error>((connection, send, recv))
    })
    .await
    .context("Operator authentication timed out")??;
    tokio::time::timeout(REQUEST_TIMEOUT, async {
        let request = wire::read(&mut recv, wire::MAX_MESSAGE).await?;
        let reply = match host.run(request).await {
            Ok(reply) => reply,
            Err(error) => {
                tracing::debug!(%error, "Operator could not call its local Mesh instance");
                wire::Reply {
                    status: 502,
                    body: serde_json::json!({"error": "local Mesh configuration service unavailable"}),
                }
            }
        };
        wire::write(&mut send, &reply, wire::MAX_MESSAGE).await?;
        send.finish()?;
        send.stopped().await?;
        Ok(())
    }).await.context("Operator request timed out")?
}
