use anyhow::{Context, Result, bail};
use mesh_llm_plugin::{
    LocalStream, PROTOCOL_VERSION, bind_side_stream, proto, read_envelope, write_envelope,
};
use proto::envelope::Payload;
use std::{path::PathBuf, time::Duration};
use tokio::{process::Command, time::timeout};

async fn exchange(stream: &mut LocalStream, id: u64, payload: Payload) -> Result<Payload> {
    write_envelope(
        stream,
        &proto::Envelope {
            protocol_version: PROTOCOL_VERSION,
            plugin_id: "ds4".into(),
            request_id: id,
            payload: Some(payload),
        },
    )
    .await?;
    let response = timeout(Duration::from_secs(10), read_envelope(stream)).await??;
    assert_eq!(response.request_id, id);
    response.payload.context("plugin response payload")
}

#[tokio::test]
async fn attach_registers_external_endpoint_and_shuts_down() -> Result<()> {
    let id = tempfile::tempdir()?;
    let stream_id = id
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .context("test listener ID")?;
    let listener = bind_side_stream("ds4-test", stream_id).await?;
    let binary = std::env::var_os("DS4_TEST_PLUGIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_ds4")));
    let mut child = Command::new(binary)
        .args(["attach", "--url", "http://127.0.0.1:8080/v1/"])
        .env("MESH_LLM_PLUGIN_ENDPOINT", listener.endpoint())
        .env_remove("MESH_LLM_PLUGIN_TRANSPORT")
        .kill_on_drop(true)
        .spawn()?;
    let mut stream = timeout(Duration::from_secs(10), listener.accept()).await??;
    let init = exchange(
        &mut stream,
        1,
        Payload::InitializeRequest(proto::InitializeRequest {
            host_protocol_version: PROTOCOL_VERSION,
            host_version: "test".into(),
            host_info_json: "{}".into(),
            mesh_visibility: proto::MeshVisibility::Private as i32,
        }),
    )
    .await?;
    let Payload::InitializeResponse(init) = init else {
        bail!("unexpected initialization response: {init:?}");
    };
    assert_eq!(init.plugin_protocol_version, PROTOCOL_VERSION);
    let manifest = init.manifest.context("plugin manifest")?;
    assert_eq!(manifest.endpoints.len(), 1);
    let endpoint = &manifest.endpoints[0];
    assert_eq!(endpoint.endpoint_id, "ds4");
    assert_eq!(endpoint.protocol.as_deref(), Some("openai_compatible"));
    assert_eq!(
        endpoint.address.as_deref(),
        Some("http://127.0.0.1:8080/v1")
    );
    assert!(!endpoint.managed_by_plugin);

    let shutdown = exchange(
        &mut stream,
        2,
        Payload::ShutdownRequest(proto::ShutdownRequest {
            reason: "test complete".into(),
        }),
    )
    .await?;
    assert!(matches!(shutdown, Payload::ShutdownResponse(_)));
    drop(stream);
    assert!(
        timeout(Duration::from_secs(10), child.wait())
            .await??
            .success()
    );
    Ok(())
}
