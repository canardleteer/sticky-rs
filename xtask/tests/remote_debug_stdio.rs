//! Exercise the standalone MCP binary against an isolated ConnectRPC owner.

#![cfg(target_os = "linux")]

use std::process::Stdio;
use std::thread;
use std::time::Duration;

use remote_debug_broker::{
    control, serve_with, wait_for_broker, ControlClient, ServeOpts, NO_BROKER,
};
use remote_debug_host::{FakeTransport, Session};
use rmcp::model::CallToolRequestParams;
use rmcp::ServiceExt;
use serde_json::json;

const TIMEOUT: Duration = Duration::from_secs(10);
const TARGET: &str = "test-panel";

#[tokio::test]
async fn stdio_discovers_tools_and_reads_a_fake_broker() {
    let runtime = tempfile::tempdir().expect("isolated XDG runtime");
    let broker_dir = runtime.path().join("sticky-rs");
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["remote-debug", "--mcp"])
        .current_dir(runtime.path())
        .env("XDG_RUNTIME_DIR", runtime.path())
        .env_remove("ESPFLASH_PORT")
        .env_remove("STICKY_UART_LOCK")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("start MCP child");
    let transport = (child.stdout.take().unwrap(), child.stdin.take().unwrap());
    let client = tokio::time::timeout(TIMEOUT, ().serve(transport))
        .await
        .expect("MCP initialize timed out")
        .expect("MCP initialize");

    tokio::time::timeout(TIMEOUT, async {
        let tools = client.list_all_tools().await.expect("list MCP tools");
        let mut names: Vec<_> = tools.iter().map(|tool| tool.name.as_ref()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "connect",
                "disconnect",
                "get-snapshot",
                "inject-button",
                "inject-touch",
                "list-targets",
                "logs",
                "reboot",
                "snapshot-ack",
                "snapshot-clear",
                "status",
                "storage",
            ]
        );
        for tool in &tools {
            assert_eq!(
                tool.output_schema.as_ref().expect("output schema")["type"],
                "object",
                "{} schema",
                tool.name
            );
        }

        let missing = client.call_tool(CallToolRequestParams::new("status")).await;
        let error = missing.expect_err("status needs an owner");
        assert!(error.to_string().contains(NO_BROKER), "{error}");
        assert!(!remote_debug_broker::endpoint_path(&broker_dir).exists());
    })
    .await
    .expect("MCP discovery timed out");

    let owner_dir = broker_dir.clone();
    let owner = thread::spawn(move || {
        serve_with(
            ServeOpts {
                dir: &owner_dir,
                listen: None,
                install_ctrlc: false,
                log: false,
                on_remember: None,
            },
            |_| Ok(Session::new(FakeTransport::tiny(), false)),
        )
    });
    wait_for_broker(&broker_dir, TIMEOUT).expect("fixture listening");
    let broker = ControlClient::open(&broker_dir).expect("open fixture");
    broker
        .connect(control::ConnectRequest {
            target: TARGET.into(),
            ..Default::default()
        })
        .expect("seed fake target");

    tokio::time::timeout(TIMEOUT, async {
        let request = CallToolRequestParams::new("status")
            .with_arguments(json!({ "name": TARGET }).as_object().unwrap().clone());
        loop {
            let status = client
                .call_tool(request.clone())
                .await
                .expect("status over MCP");
            assert_ne!(status.is_error, Some(true));
            let content: control::StatusResponse =
                serde_json::from_value(status.structured_content.expect("structured status"))
                    .expect("decode status");
            if content.connected {
                assert_eq!(
                    content.phase,
                    control::SessionPhase::SESSION_PHASE_CONNECTED
                );
                break;
            }
            assert_eq!(content.message, "pairing");
            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        let listed = client
            .call_tool(CallToolRequestParams::new("list-targets"))
            .await
            .expect("list targets over MCP");
        assert_ne!(listed.is_error, Some(true));
        let content: control::ListTargetsResponse =
            serde_json::from_value(listed.structured_content.expect("structured targets"))
                .expect("decode target list");
        assert_eq!(content.targets.len(), 1);
        assert_eq!(content.targets[0].target, TARGET);
        assert!(content.targets[0].connected);
        assert_eq!(
            content.targets[0].phase,
            control::SessionPhase::SESSION_PHASE_CONNECTED
        );

        client.cancel().await.expect("close stdio");
        assert!(child.wait().await.expect("MCP child exit").success());
    })
    .await
    .expect("MCP broker calls timed out");

    broker
        .shutdown(control::ShutdownRequest::default())
        .expect("stop fixture");
    owner.join().expect("broker thread").expect("broker exit");
}
