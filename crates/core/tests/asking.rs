//! Asking, against stand-ins on this computer.

mod common;
use common::stub;
use mixed_search_core::{
    http::Http,
    mix::{Plan, Rests, search, test},
    sources::{Ask, source},
    why::Why,
};
use serde_json::{Value, json};
use std::time::Instant;

fn ask(id: &str, key: &str, address: &str) -> Ask {
    Ask { source: source(id).unwrap(), key: key.into(), address: address.into() }
}
fn found(host: &str, n: usize) -> String {
    json!({"results": (1..=n).map(|i| json!({"title": format!("{host} {i}"), "url": format!("https://{host}/{i}"), "content": "text"})).collect::<Vec<_>>()}).to_string()
}
fn ok(body: String) -> (u16, String, String, u64) {
    (200, "content-type: application/json\r\n".into(), body, 0)
}

#[tokio::test]
async fn both_are_asked_at_once_and_all_is_kept() {
    let a = stub(|_| (200, String::new(), found("a.com", 6), 300)).await;
    let b = stub(|_| (200, String::new(), found("b.com", 6), 300)).await;
    let plan = Plan { ask: vec![ask("deepseek", "k1", &a.url), ask("tavily", "k2", &b.url)], width: 2, keep: 30 };
    let t = Instant::now();
    let got = search(&Http::default(), &Rests::default(), &plan, "q", None).await;
    assert!(t.elapsed().as_millis() < 580, "asked one after the other: {:?}", t.elapsed());
    assert_eq!(got.hits.len(), 12);
    assert_eq!(got.hits[..3].iter().map(|h| h.page.url.as_str()).collect::<Vec<_>>(), ["https://a.com/1", "https://b.com/1", "https://a.com/2"]);
    assert_eq!(got.asked.iter().map(|x| (x.id, x.found, x.why.clone())).collect::<Vec<_>>(), [("deepseek", 6, None), ("tavily", 6, None)]);
    assert!(a.seen.lock().unwrap()[0].head.contains("authorization: bearer k1"));
    let kept = search(&Http::default(), &Rests::default(), &Plan { keep: 6, ..plan.clone() }, "q", None).await;
    assert_eq!((kept.kept, kept.hits.len()), (6, 12));
    let many = search(&Http::default(), &Rests::default(), &Plan { keep: 6, ..plan }, "q", Some(16)).await;
    assert!(many.kept == 12 && b.seen.lock().unwrap()[2].body.contains("\"max_results\":10"), "{:?}", b.seen.lock().unwrap()[2]);
}

#[tokio::test]
async fn another_takes_the_place_of_one_that_fails_or_finds_nothing() {
    let refusing = stub(|_| (429, "retry-after: 90\r\n".into(), "{}".into(), 0)).await;
    let empty = stub(|_| ok(found("e.com", 0))).await;
    let good = stub(|_| ok(found("g.com", 2))).await;
    let last = stub(|_| ok(found("l.com", 2))).await;
    let plan = Plan { ask: vec![ask("deepseek", "k", &refusing.url), ask("tavily", "k", &empty.url), ask("exa", "k", &good.url), ask("searxng", "", &last.url)], width: 2, keep: 30 };
    let (http, rests) = (Http::default(), Rests::default());
    let got = search(&http, &rests, &plan, "q", None).await;
    assert_eq!(got.hits.len(), 4);
    assert_eq!(got.asked.iter().map(|x| (x.id, x.why.clone())).collect::<Vec<_>>(), [("deepseek", Some(Why::RateLimited)), ("tavily", None), ("exa", None), ("searxng", None)]);
    // it isn't asked again while it rests
    let again = search(&http, &rests, &plan, "q", None).await;
    assert_eq!(again.asked[0].why, Some(Why::Resting { minutes: 2 }));
    assert_eq!(refusing.seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn one_that_hangs_doesnt_hold_up_the_other() {
    let slow = stub(|_| (200, String::new(), found("s.com", 6), 60_000)).await;
    let good = stub(|_| ok(found("g.com", 3))).await;
    let plan = Plan { ask: vec![ask("deepseek", "k", &slow.url), ask("tavily", "k", &good.url)], width: 2, keep: 30 };
    let t = Instant::now();
    let got = search(&Http::default(), &Rests::default(), &plan, "q", None).await;
    assert!((3900..4600).contains(&t.elapsed().as_millis()), "{:?}", t.elapsed());
    assert_eq!((got.hits.len(), got.asked[0].why.clone()), (3, Some(Why::Slow)));
}

#[tokio::test]
async fn why_a_source_gave_nothing() {
    let http = Http::default();
    for (id, status, body, why) in [
        ("tavily", 401, "{}", Why::TurnedAway),
        ("tavily", 432, "{}", Why::OutOfCredit),
        ("exa", 500, "secret-key said back", Why::Server { status: 500 }),
        ("exa", 302, "", Why::Moved),
        ("exa", 200, "<html>", Why::BadReply),
        ("volcengine", 200, r#"{"ResponseMetadata":{"Error":{"CodeN":10406,"Message":"secret-key"}}}"#, Why::OutOfCredit),
        ("volcengine", 200, r#"{"ResponseMetadata":{"Error":{"CodeN":700429}}}"#, Why::RateLimited),
        ("wsa", 200, r#"{"Response":{"Error":{"Code":"AuthFailure.SignatureFailure"}}}"#, Why::TurnedAway),
        ("bocha", 200, r#"{"code":"403","msg":"secret-key"}"#, Why::Refused { code: "403".into() }),
        ("anysearch", 200, r#"{"code":7}"#, Why::Refused { code: "7".into() }),
        ("serper", 200, r#"{"message":"secret-key"}"#, Why::Refused { code: "error".into() }),
    ] {
        let s = stub(move |_| (status, "location: https://elsewhere.example/\r\n".into(), body.into(), 0)).await;
        let got = test(&http, &ask(id, "secret-key", &s.url)).await;
        assert_eq!(got.why.as_ref(), Some(&why), "{id} {status}");
        assert!(!format!("{got:?}{}{}", why.zh(), why.en()).contains("secret-key"), "{id}: the key is said");
    }
    let nobody = format!("http://127.0.0.1:{}", { std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port() });
    assert_eq!(test(&http, &ask("tavily", "k", &nobody)).await.why, Some(Why::Unreachable));
    assert_eq!(test(&http, &ask("tavily", "", "")).await.why, Some(Why::NeedsKey));
    assert_eq!(test(&http, &ask("searxng", "", "")).await.why, Some(Why::NeedsAddress));
    assert!(!format!("{:?}", ask("tavily", "secret-key", "")).contains("secret-key"));
}

#[tokio::test]
async fn parallel_and_tinyfish_without_a_key_are_asked_over_mcp() {
    let hits = json!([{"title": "t", "url": "https://example.com/t", "excerpts": ["甲", "乙"], "snippet": "s"}]);
    let inside = json!({"jsonrpc": "2.0", "id": 1, "result": {"content": [{"type": "text", "text": json!({"results": hits}).to_string()}]}}).to_string();
    // an event stream that stays open after its answer
    let s = stub(move |_| (200, "content-type: text/event-stream\r\n".into(), format!("event: message\ndata: {inside}\n\n"), 0)).await;
    for (id, tool, text) in [("parallel", "web_search", "甲 乙"), ("tinyfish", "search", "s")] {
        let pages = ask(id, "", &s.url).search(&Http::default(), " a  b ", 6).await.unwrap();
        assert_eq!((pages.len(), pages[0].text.as_str()), (1, text), "{id}");
        let seen = s.seen.lock().unwrap().last().unwrap().clone();
        let body: Value = serde_json::from_str(&seen.body).unwrap();
        assert!(seen.line.starts_with("POST /mcp ") && body["params"]["name"] == tool && seen.head.contains("accept: application/json, text/event-stream"), "{seen:?}");
        assert_eq!(seen.head.contains("x-tinyfish-access-mode: keyless"), id == "tinyfish");
    }
}

#[tokio::test]
async fn a_programming_plan_is_asked_in_a_session() {
    let s = stub(|r| {
        let head = "content-type: application/json\r\nmcp-session-id: s-1\r\n".to_string();
        if r.line.starts_with("DELETE") {
            return (200, String::new(), String::new(), 0);
        }
        let m: Value = serde_json::from_str(&r.body).unwrap();
        let result = match m["method"].as_str().unwrap() {
            "initialize" => json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}}),
            "tools/list" if m["params"]["cursor"].is_null() => json!({"tools": [{"name": "other"}], "nextCursor": "2"}),
            "tools/list" => json!({"tools": [{"name": "webSearchPrime", "inputSchema": {"properties": {"count": {}}}}]}),
            "tools/call" => json!({"content": [{"type": "text", "text": json!([{"title": "t", "link": "https://example.com/t", "content": "c"}]).to_string()}]}),
            _ => return (202, head, String::new(), 0),
        };
        (200, head, json!({"jsonrpc": "2.0", "id": m["id"], "result": result}).to_string(), 0)
    })
    .await;
    let pages = ask("zhipu-coding", "k", &s.url).search(&Http::default(), "q", 4).await.unwrap();
    assert_eq!((pages.len(), pages[0].url.as_str()), (1, "https://example.com/t"));
    let seen = s.seen.lock().unwrap().clone();
    let call: Value = serde_json::from_str(&seen[4].body).unwrap();
    assert_eq!(call["params"], json!({"name": "webSearchPrime", "arguments": {"search_query": "q", "count": 4}}));
    assert!(seen[4].head.contains("mcp-session-id: s-1") && seen[4].head.contains("mcp-protocol-version: 2025-06-18") && seen[5].line.starts_with("DELETE"), "{seen:?}");
    assert!(seen.iter().all(|r| r.head.contains("authorization: bearer k")));
}
