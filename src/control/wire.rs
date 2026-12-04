use anyhow::{Result, ensure};
use iroh::endpoint::{RecvStream, SendStream};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

pub(super) const MAX_CERTIFICATE: usize = 16 * 1024;
pub(super) const MAX_MESSAGE: usize = 8 * 1024 * 1024;

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Request {
    GetConfig,
    ScanInventory,
    ModelIntent {
        intent: super::ModelAction,
    },
    KvCache {
        action: super::CacheAction,
    },
    ApplyConfig {
        expected_revision: u64,
        input: ApplyInput,
    },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ApplyInput {
    pub(super) config: Value,
    #[serde(default)]
    pub(super) plugin_command_approvals: Vec<Value>,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Reply {
    pub(super) status: u16,
    pub(super) body: Value,
}

pub(super) async fn read<T: DeserializeOwned>(recv: &mut RecvStream, limit: usize) -> Result<T> {
    let mut size = [0; 4];
    recv.read_exact(&mut size).await?;
    let size = u32::from_be_bytes(size) as usize;
    ensure!(size <= limit, "Operator message exceeds {limit} bytes");
    let mut payload = vec![0; size];
    recv.read_exact(&mut payload).await?;
    Ok(serde_json::from_slice(&payload)?)
}

pub(super) async fn write(
    send: &mut SendStream,
    data: &impl Serialize,
    limit: usize,
) -> Result<()> {
    let payload = serde_json::to_vec(data)?;
    ensure!(
        payload.len() <= limit,
        "Operator message exceeds {limit} bytes"
    );
    send.write_all(&u32::try_from(payload.len())?.to_be_bytes())
        .await?;
    send.write_all(&payload).await?;
    Ok(())
}
