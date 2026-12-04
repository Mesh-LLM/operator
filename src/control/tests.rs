use super::*;
use serde_json::json;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

#[tokio::test]
async fn same_owner_carries_configuration_over_operator_quic() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let token = directory.path().join("local-token");
    std::fs::write(&token, "test-local-token")?;
    let http = TcpListener::bind("127.0.0.1:0").await?;
    let host = mesh::LocalMesh::new(http.local_addr()?.port(), token)?;
    let server = bind_endpoint(new_key()?, ([127, 0, 0, 1], 0).into(), true).await?;
    let client = bind_endpoint(new_key()?, ([127, 0, 0, 1], 0).into(), false).await?;
    let target = EndpointAddr::new(server.id()).with_ip_addr(server.bound_sockets()[0]);
    let owner = OwnerKeypair::generate();
    let trust = TrustStore::default();
    let listener = tokio::spawn(listener::serve(
        server.clone(),
        owner.clone(),
        trust.clone(),
        host,
    ));

    let wrong_owner = OwnerKeypair::generate();
    assert!(
        call_remote(
            &client,
            target.clone(),
            &wrong_owner,
            &trust,
            &Request::GetConfig
        )
        .await
        .is_err()
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(40), http.accept())
            .await
            .is_err()
    );

    let mesh = tokio::spawn(async move {
        let (stream, _) = http.accept().await?;
        let mut stream = BufReader::new(stream);
        let mut line = String::new();
        stream.read_line(&mut line).await?;
        assert!(line.starts_with("GET /api/runtime/config "));
        let mut authorized = false;
        loop {
            line.clear();
            stream.read_line(&mut line).await?;
            if line.trim().is_empty() {
                break;
            }
            authorized |= line.split_once(':').is_some_and(|(name, value)| {
                name.eq_ignore_ascii_case("authorization")
                    && value.trim() == "Bearer test-local-token"
            });
        }
        assert!(
            authorized,
            "Operator must authenticate with the local Mesh credential"
        );
        let body = r#"{"revision":3,"config":{"version":1}}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.get_mut().write_all(response.as_bytes()).await?;
        Ok::<_, anyhow::Error>(())
    });

    let reply = call_remote(&client, target, &owner, &trust, &Request::GetConfig).await;
    server.close().await;
    client.close().await;
    listener.await??;
    mesh.await??;
    let reply = reply?;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.body, json!({"revision":3, "config":{"version":1}}));
    Ok(())
}
