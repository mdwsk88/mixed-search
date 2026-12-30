//! One request and its reply. Redirects are not followed, a reply is held to
//! 10 MB, and an address on this computer or its network goes past the proxy.

use crate::why::Why;
use reqwest::{Client, header, redirect::Policy};
use serde_json::Value;
use std::time::Duration;
use url::Url;

const MOST_BYTES: usize = 10 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Req {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Option<Value>,
}

#[derive(Debug, Default)]
pub struct Reply {
    pub status: u16,
    /// Seconds.
    pub retry_after: Option<u64>,
    pub event_stream: bool,
    pub session: Option<String>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    pub fn json(&self) -> Option<Value> {
        serde_json::from_slice(&self.body).ok().filter(Value::is_object)
    }
}

#[derive(Clone)]
pub struct Http {
    outside: Client,
    inside: Client,
}

impl Default for Http {
    fn default() -> Self {
        let base = || Client::builder().redirect(Policy::none()).connect_timeout(Duration::from_secs(6)).user_agent(concat!("mixed-search/", env!("CARGO_PKG_VERSION")));
        // neither can fail but for a broken TLS library, which nothing here works without
        Http { outside: base().build().expect("http client"), inside: base().no_proxy().build().expect("http client") }
    }
}

/// On this computer or its own network, where a proxy for the web doesn't reach.
pub fn near(url: &str) -> bool {
    match Url::parse(url).ok().as_ref().and_then(|u| u.host().map(|h| h.to_owned())) {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback() || (ip.segments()[0] & 0xfe00) == 0xfc00 || (ip.segments()[0] & 0xffc0) == 0xfe80,
        Some(url::Host::Domain(d)) => d == "localhost" || d.ends_with(".localhost") || d.ends_with(".local") || !d.contains('.'),
        None => false,
    }
}

impl Http {
    /// `enough` ends the reading early: an event stream may stay open after its answer.
    pub async fn send(&self, req: Req, enough: impl Fn(&[u8]) -> bool) -> Result<Reply, Why> {
        let client = if near(&req.url) { &self.inside } else { &self.outside };
        let mut r = client.request(req.method.parse().map_err(|_| Why::BadReply)?, &req.url);
        if !req.headers.iter().any(|(name, _)| *name == "accept") {
            r = r.header(header::ACCEPT, "application/json");
        }
        for (name, value) in req.headers {
            r = r.header(name, value);
        }
        if let Some(body) = req.body {
            r = r.header(header::CONTENT_TYPE, "application/json").body(body.to_string());
        }
        let mut res = r.send().await.map_err(|e| if e.is_timeout() { Why::Slow } else { Why::Unreachable })?;
        let head = |name: &str| res.headers().get(name).and_then(|v| v.to_str().ok()).map(str::trim).map(String::from);
        let mut reply = Reply {
            status: res.status().as_u16(),
            retry_after: head("retry-after").and_then(|s| s.parse().ok()),
            event_stream: head("content-type").is_some_and(|t| t.to_ascii_lowercase().contains("text/event-stream")),
            session: head("mcp-session-id"),
            body: Vec::new(),
        };
        while let Some(chunk) = res.chunk().await.map_err(|_| Why::Unreachable)? {
            if reply.body.len() + chunk.len() > MOST_BYTES {
                return Err(Why::BadReply);
            }
            reply.body.extend_from_slice(&chunk);
            if enough(&reply.body) {
                break;
            }
        }
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::near;

    #[test]
    fn what_is_near() {
        for u in ["http://127.0.0.1:8080/search", "http://localhost/", "http://192.168.1.5:8888", "http://nas.local", "http://searx/", "http://[::1]/", "http://10.0.0.3/"] {
            assert!(near(u), "{u}");
        }
        for u in ["https://api.tavily.com/search", "http://8.8.8.8/", "https://localhost.example.com/", "nonsense"] {
            assert!(!near(u), "{u}");
        }
    }
}
