//! The sources asked over MCP: Parallel and TinyFish without a key, in one
//! call with no session, and the two programming plans, which want a session.

use crate::{
    http::{Http, Reply, Req},
    page::{Page, field},
    sources::{Ask, Fail, read, status_fail},
    why::Why,
};
use serde_json::{Value, json};
use std::time::Duration;

const PROTOCOL: &str = "2025-11-25";
const PROTOCOLS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

pub(crate) struct Call {
    id: &'static str,
    endpoint: String,
    headers: Vec<(&'static str, String)>,
    /// The first of these the server has.
    tools: &'static [&'static str],
    args: Value,
    n: usize,
    session: bool,
}

pub(crate) fn call_for(ask: &Ask, query: &str, n: usize) -> Option<Call> {
    let own = !ask.address.trim().is_empty();
    let q = query.split_whitespace().collect::<Vec<_>>().join(" ");
    let at = |usual: &str| if own { format!("{}/mcp", ask.base()) } else { usual.into() };
    let (endpoint, headers, tools, args, session): (_, _, &'static [&'static str], _, _) = match ask.source.id {
        "parallel" if ask.key.is_empty() => (at("https://mcp.parallel.ai/mcp"), vec![], &["web_search"], json!({"objective": q, "search_queries": [q]}), false),
        "tinyfish" if ask.key.is_empty() => (at("https://agent.tinyfish.ai/mcp"), vec![("x-tinyfish-access-mode", "keyless".into())], &["search"], json!({"query": q, "domain_type": "web"}), false),
        "zai-coding" | "zhipu-coding" => {
            let auth = vec![("authorization", format!("Bearer {}", ask.key))];
            (format!("{}{}", ask.base(), ask.source.paths[0]), auth, &["web_search_prime", "webSearchPrime"], json!({"search_query": q}), true)
        }
        _ => return None,
    };
    Some(Call { id: ask.source.id, endpoint, headers, tools, args, n, session })
}

#[derive(Default)]
struct Session {
    id: String,
    protocol: String,
    asked: u64,
}

impl Call {
    pub(crate) async fn run(self, http: &Http) -> Result<Vec<Page>, Fail> {
        let result = if self.session {
            let mut s = Session::default();
            let got = self.in_session(http, &mut s).await;
            if !s.id.is_empty() {
                // the server may drop the session now; it is told, not waited for
                let _ = tokio::time::timeout(Duration::from_secs(1), http.send(self.req("DELETE", &s, None), |_| true)).await;
            }
            got?
        } else {
            self.ask(http, &mut Session::default(), "tools/call", json!({"name": self.tools[0], "arguments": self.args})).await?.0
        };
        if result.get("isError") == Some(&Value::Bool(true)) {
            return Err(Why::Refused { code: "tool error".into() }.into());
        }
        Ok(read(self.id, &json!({"results": found(&result).ok_or(Why::BadReply)?}))?)
    }

    async fn in_session(&self, http: &Http, s: &mut Session) -> Result<Value, Fail> {
        let hello = json!({"protocolVersion": PROTOCOL, "capabilities": {}, "clientInfo": {"name": "mixed-search", "version": env!("CARGO_PKG_VERSION")}});
        let (hello, id) = self.ask(http, s, "initialize", hello).await?;
        s.id = id.filter(|i| !i.is_empty() && i.bytes().all(|b| (0x21..=0x7e).contains(&b))).ok_or(Why::BadReply)?;
        let protocol = hello["protocolVersion"].as_str().unwrap_or_default();
        if !PROTOCOLS.contains(&protocol) || !hello["capabilities"]["tools"].is_object() {
            return Err(Why::BadReply.into());
        }
        s.protocol = protocol.into();
        let reply = http.send(self.req("POST", s, Some(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))), |_| true).await?;
        if !reply.ok() {
            return Err(status_fail(reply.status, reply.retry_after));
        }
        let mut cursor = Value::Null;
        for _ in 0..20 {
            let (list, _) = self.ask(http, s, "tools/list", if cursor.is_null() { json!({}) } else { json!({"cursor": cursor}) }).await?;
            let tools = list["tools"].as_array().ok_or(Why::BadReply)?;
            if let Some(tool) = self.tools.iter().find_map(|name| tools.iter().find(|t| t["name"] == *name)) {
                let mut args = self.args.clone();
                if tool["inputSchema"]["properties"].get("count").is_some() {
                    args["count"] = json!(self.n);
                }
                return Ok(self.ask(http, s, "tools/call", json!({"name": tool["name"], "arguments": args})).await?.0);
            }
            cursor = list["nextCursor"].clone();
            if cursor.as_str().is_none_or(str::is_empty) {
                break;
            }
        }
        Err(Why::BadReply.into())
    }

    fn req(&self, method: &'static str, s: &Session, body: Option<Value>) -> Req {
        let mut headers = self.headers.clone();
        headers.push(("accept", "application/json, text/event-stream".into()));
        if !s.id.is_empty() {
            headers.push(("mcp-session-id", s.id.clone()));
        }
        if !s.protocol.is_empty() {
            headers.push(("mcp-protocol-version", s.protocol.clone()));
        }
        Req { method, url: self.endpoint.clone(), headers, body }
    }

    /// The result of one request, and the session's id when the reply names one.
    async fn ask(&self, http: &Http, s: &mut Session, method: &str, params: Value) -> Result<(Value, Option<String>), Fail> {
        s.asked += 1;
        let id = s.asked;
        let body = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let reply = http.send(self.req("POST", s, Some(body)), |so_far| answer(so_far, true, id).is_some()).await?;
        if !reply.ok() {
            return Err(status_fail(reply.status, reply.retry_after));
        }
        let Reply { event_stream, body, session, .. } = reply;
        let message = answer(&body, event_stream, id).ok_or(Why::BadReply)?;
        match message.get("result") {
            Some(result) if result.is_object() => Ok((result.clone(), session)),
            _ if message.get("error").is_some() => Err(Why::Refused { code: message["error"]["code"].as_i64().map_or("error".into(), |c| c.to_string()) }.into()),
            _ => Err(Why::BadReply.into()),
        }
    }
}

/// The message that answers request `id`: the body itself, or an event in it.
fn answer(body: &[u8], event_stream: bool, id: u64) -> Option<Value> {
    let ours = |v: &Value| v["id"] == id && v["jsonrpc"] == "2.0";
    if !event_stream {
        return serde_json::from_slice(body).ok().filter(ours);
    }
    let text = String::from_utf8_lossy(body).replace("\r\n", "\n");
    text.split("\n\n").find_map(|event| {
        let data: Vec<&str> = event.lines().filter_map(|l| l.strip_prefix("data:")).map(|d| d.strip_prefix(' ').unwrap_or(d)).collect();
        serde_json::from_str(&data.join("\n")).ok().filter(ours)
    })
}

/// The list of hits in a tool's result: in its structured content, or in a
/// text part that holds JSON, itself in quotes on some servers.
fn found(result: &Value) -> Option<Value> {
    fn list(v: &Value, depth: u8) -> Option<Value> {
        match v {
            Value::String(s) if depth > 0 => list(&serde_json::from_str(s).ok()?, depth - 1),
            Value::Array(_) => Some(v.clone()),
            Value::Object(_) => ["results", "search_result"].iter().map(|k| field(v, k)).find(|x| x.is_array()).cloned(),
            _ => None,
        }
    }
    list(&result["structuredContent"], 3).or_else(|| result["content"].as_array()?.iter().filter(|p| p["type"] == "text").find_map(|p| list(&p["text"], 3)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_is_found_only_when_it_is_whole() {
        let one = "event: message\r\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"x\"}\r\n\r\ndata: {\"jsonrpc\":\"2.0\",\"id\":3,\r\ndata: \"result\":{}}";
        assert!(answer(one.as_bytes(), true, 3).is_some());
        assert!(answer(&one.as_bytes()[..one.len() - 4], true, 3).is_none());
        assert!(answer(one.as_bytes(), true, 4).is_none());
        assert!(answer(br#"{"jsonrpc":"2.0","id":1,"result":{}}"#, false, 1).is_some());
    }

    #[test]
    fn hits_are_found_however_they_are_wrapped() {
        let hits = json!([{"title": "t"}]);
        let quoted = Value::String(Value::String(hits.to_string()).to_string());
        for r in [
            json!({"structuredContent": {"results": hits}}),
            json!({"content": [{"type": "image"}, {"type": "text", "text": json!({"results": hits}).to_string()}]}),
            json!({"content": [{"type": "text", "text": json!({"search_result": hits}).to_string()}]}),
            json!({"content": [{"type": "text", "text": quoted}]}),
        ] {
            assert_eq!(found(&r).as_ref(), Some(&hits), "{r}");
        }
        assert_eq!(found(&json!({"content": [{"type": "text", "text": "sorry"}]})), None);
    }
}
