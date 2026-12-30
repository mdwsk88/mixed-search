//! Every engine is asked, and read, as magpie-search-mix's JavaScript does it
//! (scripts/golden.mjs writes what that does).

use mixed_search_core::{
    page::{Page, when},
    sources::{Ask, SOURCES, read, source},
};
use serde_json::Value;
use std::collections::BTreeSet;

#[test]
fn as_the_javascript_one() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("golden/sources.json")).unwrap();
    let said = |v: &Value| v.as_str().unwrap().to_string();
    let mut seen = BTreeSet::new();
    for c in &cases {
        let id = said(&c["id"]);
        let what = format!("{id}, key {}, own address {}", c["key"], c["own"]);
        let ask = Ask { source: source(&id).unwrap(), key: said(&c["key"]), address: said(&c["own"]) };
        let n = c["n"].as_u64().unwrap() as usize;
        let mut req = ask.request(c["query"].as_str().unwrap(), n);
        req.headers.sort();
        assert_eq!(req.method, c["request"]["method"], "{what}");
        assert_eq!(req.url, c["request"]["url"], "{what}");
        assert_eq!(req.body.unwrap_or(Value::Null), c["request"]["body"], "{what}");
        let headers = c["request"]["headers"].as_object().unwrap().iter().filter(|(k, _)| *k != "content-type").map(|(k, v)| (k.clone(), said(v)));
        assert_eq!(req.headers.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<Vec<_>>(), headers.collect::<Vec<_>>(), "{what}");
        let pages: Vec<Page> = c["pages"].as_array().unwrap().iter().map(|p| Page { title: said(&p["title"]), url: said(&p["url"]), text: said(&p["text"]), age: when(&said(&p["age"])).into() }).collect();
        assert_eq!(read(&id, &c["reply"]).unwrap(), pages, "{what}");
        seen.insert(id);
    }
    let left: Vec<&str> = SOURCES.iter().map(|s| s.id).filter(|id| !seen.contains(*id)).collect();
    assert_eq!(left, ["zhipu-coding", "zai-coding"], "these are asked over MCP: tests/asking.rs");
}
