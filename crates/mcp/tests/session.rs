//! A client's session with the program, its engines stand-ins on this computer.

#[path = "../../core/tests/common/mod.rs"]
mod common;
use common::stub;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
    time::timeout,
};

struct Session {
    child: Child,
    to: Option<ChildStdin>,
    from: Lines<BufReader<ChildStdout>>,
    home: PathBuf,
}

impl Session {
    fn start(name: &str, settings: Value, keys: Value) -> Session {
        let home = std::env::temp_dir().join(format!("mixed-search-mcp-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("settings.json"), settings.to_string()).unwrap();
        std::fs::write(home.join("keys.json"), keys.to_string()).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_mixed-search-mcp"))
            .env("MIXED_SEARCH_HOME", &home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        Session { to: child.stdin.take(), from: BufReader::new(child.stdout.take().unwrap()).lines(), child, home }
    }
    async fn say(&mut self, line: &str) {
        self.to.as_mut().unwrap().write_all(format!("{line}\n").as_bytes()).await.unwrap();
    }
    async fn hear(&mut self) -> Value {
        let line = timeout(Duration::from_secs(20), self.from.next_line()).await.expect("no answer").unwrap().unwrap();
        serde_json::from_str(&line).unwrap()
    }
    async fn ask(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.say(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()).await;
        self.hear().await
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

fn hits(host: &str, n: usize) -> String {
    json!({"results": (1..=n).map(|i| json!({"title": format!("{host} {i}"), "url": format!("https://{host}/{i}"), "content": "正文", "date": "2026-12-30"})).collect::<Vec<_>>()}).to_string()
}
fn own(a: &str, b: &str) -> Value {
    json!({"strategy": "own", "own": ["deepseek", "tavily"], "addresses": {"deepseek": a, "tavily": b}})
}
fn keys() -> Value {
    json!({"deepseek": "k1", "tavily": "made-up-2"})
}

#[tokio::test]
async fn a_session_from_hello_to_goodbye() {
    let a = stub(|_| (200, String::new(), hits("a.com", 6), 0)).await;
    let b = stub(|_| (200, String::new(), hits("b.com", 6), 0)).await;
    let mut s = Session::start("whole", own(&a.url, &b.url), keys());
    let hello = s.ask(1, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}})).await;
    assert_eq!((hello["result"]["protocolVersion"].as_str(), hello["result"]["serverInfo"]["name"].as_str()), (Some("2025-06-18"), Some("mixed-search")));
    s.say(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).await;
    let tools = s.ask(2, "tools/list", json!({})).await;
    assert_eq!(tools["result"]["tools"][0]["name"], "web_search");
    let got = s.ask(3, "tools/call", json!({"name": "web_search", "arguments": {"query": " 鸿蒙 ", "count": 2}})).await;
    assert_eq!(got["result"]["isError"], false);
    assert_eq!(got["result"]["content"][0]["text"].as_str().unwrap().lines().take(5).collect::<Vec<_>>(), ["1. a.com 1", "https://a.com/1", "Date: 2026-12-30", "正文", ""]);
    assert_eq!(got["result"]["content"][0]["text"].as_str().unwrap().matches("https://").count(), 2);
    assert_eq!(serde_json::from_str::<Value>(&a.seen.lock().unwrap()[0].body).unwrap(), json!({"query": "鸿蒙", "count": 6}));
    // a change in the settings holds for the session that is open
    std::fs::write(s.home.join("settings.json"), own(&b.url, &b.url).to_string()).unwrap();
    s.ask(4, "tools/call", json!({"name": "web_search", "arguments": {"query": "x"}})).await;
    assert_eq!((a.seen.lock().unwrap().len(), b.seen.lock().unwrap().len()), (1, 3));
    drop(s.to.take());
    assert!(timeout(Duration::from_secs(3), s.child.wait()).await.expect("it stays when its client is gone").unwrap().success());
}

#[tokio::test]
async fn what_it_doesnt_know_it_says_so() {
    let mut s = Session::start("odd", json!({}), json!({}));
    assert_eq!(s.ask(1, "initialize", json!({"protocolVersion": "2099-01-01"})).await["result"]["protocolVersion"], "2025-11-25");
    s.say("not json").await;
    assert_eq!(s.hear().await["error"]["code"], -32700);
    assert_eq!(s.ask(2, "resources/list", json!({})).await["error"]["code"], -32601);
    assert_eq!(s.ask(3, "tools/call", json!({"name": "rm"})).await["error"]["code"], -32602);
    assert_eq!(s.ask(4, "tools/call", json!({"name": "web_search", "arguments": {"query": "  "}})).await["error"]["code"], -32602);
    assert_eq!(s.ask(5, "ping", json!({})).await["result"], json!({}));
}

#[tokio::test]
async fn all_down_is_an_error_without_the_keys() {
    let down = stub(|_| (401, String::new(), "made-up-2".into(), 0)).await;
    let mut s = Session::start("down", own(&down.url, &down.url), keys());
    let got = s.ask(1, "tools/call", json!({"name": "web_search", "arguments": {"query": "x"}})).await;
    assert_eq!(got["result"]["isError"], true);
    assert_eq!(got["result"]["content"][0]["text"], "The search failed. deepseek: key turned away; tavily: key turned away");
}

#[tokio::test]
async fn searches_run_side_by_side_and_can_be_called_off() {
    let slow = stub(|r| (200, String::new(), hits("s.com", 1), if r.body.contains("slow") { 5000 } else { 0 })).await;
    let mut s = Session::start("many", own(&slow.url, &slow.url), keys());
    let t = Instant::now();
    s.say(r#"{"jsonrpc":"2.0","id":"a","method":"tools/call","params":{"name":"web_search","arguments":{"query":"slow"}}}"#).await;
    assert_eq!(s.ask(2, "tools/call", json!({"name": "web_search", "arguments": {"query": "quick"}})).await["id"], 2);
    s.say(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"a"}}"#).await;
    assert_eq!(s.ask(3, "ping", json!({})).await["id"], 3);
    assert!(t.elapsed() < Duration::from_secs(3));
    assert!(timeout(Duration::from_secs(6), s.from.next_line()).await.is_err(), "a search called off still answered");
}
