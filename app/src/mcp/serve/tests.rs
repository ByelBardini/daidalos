use serde_json::{Value, json};
use tokio::io::{
    AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf,
};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::*;
use crate::mcp::test_support::TestMcp;

struct Client {
    replies: Lines<BufReader<ReadHalf<DuplexStream>>>,
    requests: WriteHalf<DuplexStream>,
}

impl Client {
    async fn send(&mut self, message: Value) {
        let line = format!("{message}\n");
        self.requests.write_all(line.as_bytes()).await.unwrap();
    }

    async fn ask(&mut self, id: u32, method: &str, params: Value) -> Value {
        let request = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.send(request).await;
        let line = self.replies.next_line().await.unwrap().unwrap();
        serde_json::from_str(&line).unwrap()
    }

    async fn call(&mut self, id: u32, tool: &str, arguments: Value) -> Value {
        let params = json!({ "name": tool, "arguments": arguments });
        self.ask(id, "tools/call", params).await
    }

    async fn initialize(&mut self) -> Value {
        let params = json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "0" },
        });
        let reply = self.ask(1, "initialize", params).await;
        let done = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        self.send(done).await;
        reply
    }
}

fn client_over(stream: DuplexStream) -> Client {
    let (reading, requests) = tokio::io::split(stream);
    Client {
        replies: BufReader::new(reading).lines(),
        requests,
    }
}

async fn started() -> (
    TestMcp,
    Client,
    oneshot::Sender<()>,
    JoinHandle<Result<(), McpError>>,
) {
    let mcp = TestMcp::new().await;
    let (near, far) = tokio::io::duplex(1 << 16);
    let (stop, stopped) = oneshot::channel::<()>();
    let stopped = async move {
        if stopped.await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    let session = tokio::spawn(serve_until(mcp.server.clone(), far, stopped));
    (mcp, client_over(near), stop, session)
}

#[tokio::test]
async fn a_client_lists_the_tools_and_calls_them() {
    let (_mcp, mut client, _stop, _session) = started().await;
    let hello = client.initialize().await;
    assert_eq!(hello["result"]["serverInfo"]["name"], json!("daidalos"));
    let listed = client.ask(2, "tools/list", json!({})).await;
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|tool| tool["name"] == "create_map"));
    let created = client
        .call(3, "create_map", json!({ "name": "Cripta" }))
        .await;
    assert_eq!(created["result"]["isError"], json!(false));
    let text = created["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("Cripta"), "{text}");
}

#[tokio::test]
async fn refusals_and_unknown_parameters_come_back_as_error_results() {
    let (_mcp, mut client, _stop, _session) = started().await;
    client.initialize().await;
    for (id, arguments, expected) in [
        (2, json!({ "name": " " }), r#"invalid name " ""#),
        (
            3,
            json!({ "name": "A", "color": "red" }),
            "unknown field `color`",
        ),
    ] {
        let refused = client.call(id, "create_map", arguments).await;
        assert_eq!(refused["result"]["isError"], json!(true), "{refused}");
        let text = refused["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains(expected), "{text}");
    }
}

#[tokio::test]
async fn closing_the_client_ends_the_session() {
    let (_mcp, mut client, _stop, session) = started().await;
    client.initialize().await;
    drop(client);
    assert!(session.await.unwrap().is_ok());
}

#[tokio::test]
async fn a_stop_before_the_handshake_leaves_at_once() {
    let (_mcp, _client, stop, session) = started().await;
    stop.send(()).unwrap();
    assert!(session.await.unwrap().is_ok());
}

#[tokio::test]
async fn a_stop_waits_for_the_running_call_before_leaving() {
    let (mcp, mut client, stop, mut session) = started().await;
    client.initialize().await;
    let gate = mcp.server.running_calls();
    let running = gate.read().await;
    stop.send(()).unwrap();
    let early = tokio::time::timeout(std::time::Duration::from_millis(100), &mut session).await;
    assert!(early.is_err(), "left while a call was running");
    drop(running);
    assert!(session.await.unwrap().is_ok());
}
