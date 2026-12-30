//! The search engines there are: what each is asked, and how its reply is read.
//! Ported from magpie-search-mix (MIT), whose adapters follow yetone/magpie's
//! (MIT). tests/golden/sources.json holds what those ask and read.

use crate::{
    config::NAME,
    http::{Http, Req},
    page::{PAGE_TEXT, Page, field, first_chars, first_of, plain, short_query, text},
    remote_mcp,
    why::Why,
};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Zh,
    En,
}
use Lang::{En, Zh};

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub id: &'static str,
    pub name: &'static str,
    pub base: &'static str,
    /// Parts of its address an own address may be given with.
    #[serde(skip)]
    pub paths: &'static [&'static str],
    /// It answers with no key.
    pub free: bool,
    pub needs_address: bool,
    /// A Chinese company's.
    pub cn: bool,
    /// What it found alone of what there was to find, in percent: in 34 Chinese and 46
    /// English questions, and in all; six results each (2026-10 and 2026-12). None for one
    /// not measured.
    pub score: Option<[u8; 3]>,
    /// The highest score of all in this language, with no key needed. The two together,
    /// six results in all, found 98 %; the best one alone 93 %.
    pub best: Option<Lang>,
    /// Where a key is had.
    pub keys: &'static str,
}

const fn s(id: &'static str, name: &'static str, base: &'static str, paths: &'static [&'static str], keys: &'static str) -> Source {
    Source { id, name, base, paths, free: false, needs_address: false, cn: false, score: None, best: None, keys }
}
const fn free(mut x: Source) -> Source {
    x.free = true;
    x
}
const fn cn(mut x: Source) -> Source {
    x.cn = true;
    x
}
const fn scored(mut x: Source, score: [u8; 3]) -> Source {
    x.score = Some(score);
    x
}
const fn best(mut x: Source, lang: Lang, score: [u8; 3]) -> Source {
    x.best = Some(lang);
    free(scored(x, score))
}

/// In the order they are offered in, and taken in by a strategy.
pub static SOURCES: [Source; 31] = [
    best(s("keenable", "Keenable", "https://api.keenable.ai", &["/v1/search", "/v1/search/public"], "https://keenable.ai/login"), Zh, [92, 93, 93]),
    scored(cn(s("deepseek", "DeepSeek", "https://api.deepseek.com", &["/v1/tools/search"], "https://platform.deepseek.com/api_keys")), [86, 73, 79]),
    cn(s("volcengine", "豆包搜索", "https://open.feedcoopapi.com", &["/search_api/web_search"], "https://console.volcengine.com/search-infinity/web-search")),
    cn(s("bocha", "博查", "https://api.bochaai.com", &["/v1/web-search"], "https://open.bochaai.com")),
    cn(s("wsa", "元宝搜索", "https://api.wsa.cloud.tencent.com", &["/SearchPro"], "https://console.cloud.tencent.com/wsapi")),
    cn(s("metaso", "秘塔", "https://metaso.cn", &["/api/v1/search"], "https://metaso.cn/search-api/api-keys")),
    cn(s("zhipu", "智谱", "https://open.bigmodel.cn", &["/api/paas/v4/web_search"], "https://open.bigmodel.cn/usercenter/apikeys")),
    cn(s("zhipu-coding", "智谱编程套餐", "https://open.bigmodel.cn", &["/api/mcp/web_search_prime/mcp"], "https://open.bigmodel.cn/usercenter/apikeys")),
    cn(s("moonshot-cn", "Moonshot 中国站", "https://api.moonshot.cn", &["/v1/tools/search"], "https://platform.moonshot.cn/console/api-keys")),
    cn(s("stepfun", "阶跃星辰", "https://api.stepfun.com", &["/v1/search"], "https://platform.stepfun.com")),
    free(s("anysearch", "AnySearch", "https://api.anysearch.com", &["/v1/search"], "https://www.anysearch.com")),
    best(s("parallel", "Parallel", "https://api.parallel.ai", &["/v1/search", "/mcp"], "https://platform.parallel.ai"), En, [91, 95, 93]),
    scored(s("tavily", "Tavily", "https://api.tavily.com", &["/search"], "https://app.tavily.com"), [81, 89, 86]),
    s("exa", "Exa", "https://api.exa.ai", &["/search"], "https://dashboard.exa.ai/api-keys"),
    s("brave", "Brave Search", "https://api.search.brave.com", &["/res/v1/web/search"], "https://api-dashboard.search.brave.com/app/keys"),
    s("firecrawl", "Firecrawl", "https://api.firecrawl.dev", &["/v2/search"], "https://www.firecrawl.dev/app/api-keys"),
    s("perplexity", "Perplexity", "https://api.perplexity.ai", &["/search"], "https://www.perplexity.ai/account/api"),
    s("serper", "Serper", "https://google.serper.dev", &["/search"], "https://serper.dev/api-keys"),
    s("serpapi", "SerpApi", "https://serpapi.com", &["/search"], "https://serpapi.com/manage-api-key"),
    s("kagi", "Kagi", "https://kagi.com", &["/api/v1/search"], "https://kagi.com/settings/api"),
    s("linkup", "Linkup", "https://api.linkup.so", &["/v1/search"], "https://app.linkup.so"),
    s("jina", "Jina", "https://s.jina.ai", &["/search"], "https://jina.ai/api-dashboard"),
    s("querit", "Querit", "https://api.querit.ai", &["/v1/search"], "https://www.querit.ai"),
    s("search1api", "Search1API", "https://api.search1api.com", &["/search"], "https://s1.dev"),
    s("ollama", "Ollama", "https://ollama.com", &["/api/web_search"], "https://ollama.com/settings/keys"),
    s("moonshot", "Moonshot", "https://api.moonshot.ai", &["/v1/tools/search"], "https://platform.moonshot.ai/console/api-keys"),
    s("zai", "Z.ai", "https://api.z.ai", &["/api/paas/v4/web_search"], "https://z.ai/manage-apikey/apikey-list"),
    s("zai-coding", "Z.ai 编程套餐", "https://api.z.ai", &["/api/mcp/web_search_prime/mcp"], "https://z.ai/manage-apikey/apikey-list"),
    free(s("tinyfish", "TinyFish", "https://api.search.tinyfish.ai/", &["/mcp"], "https://agent.tinyfish.ai/api-keys")),
    free(scored(s("you", "You.com", "https://ydc-index.io", &["/v1/search", "/v1/agents/search"], "https://you.com/platform"), [88, 93, 90])),
    Source { free: true, needs_address: true, ..s("searxng", "SearXNG", "", &["/search"], "https://docs.searxng.org") },
];

/// What the measured ones found together, in percent of the same questions: with six results
/// in all and with ten, over every order they may be asked in. The two best are in the order
/// the usual mix has.
static TOGETHER: [(&[&str], [u8; 2]); 25] = [
    (&["keenable", "parallel"], [98, 99]),
    (&["keenable", "deepseek"], [90, 94]),
    (&["keenable", "tavily"], [94, 97]),
    (&["keenable", "you"], [93, 96]),
    (&["deepseek", "parallel"], [92, 95]),
    (&["deepseek", "tavily"], [88, 93]),
    (&["deepseek", "you"], [94, 95]),
    (&["parallel", "tavily"], [95, 96]),
    (&["parallel", "you"], [96, 96]),
    (&["tavily", "you"], [93, 96]),
    (&["keenable", "deepseek", "parallel"], [93, 97]),
    (&["keenable", "deepseek", "tavily"], [92, 96]),
    (&["keenable", "deepseek", "you"], [95, 96]),
    (&["keenable", "parallel", "tavily"], [94, 98]),
    (&["keenable", "parallel", "you"], [96, 98]),
    (&["keenable", "tavily", "you"], [94, 97]),
    (&["deepseek", "parallel", "tavily"], [93, 95]),
    (&["deepseek", "parallel", "you"], [95, 97]),
    (&["deepseek", "tavily", "you"], [92, 96]),
    (&["parallel", "tavily", "you"], [96, 98]),
    (&["keenable", "deepseek", "parallel", "tavily"], [93, 96]),
    (&["keenable", "deepseek", "parallel", "you"], [95, 96]),
    (&["keenable", "deepseek", "tavily", "you"], [94, 96]),
    (&["keenable", "parallel", "tavily", "you"], [95, 98]),
    (&["deepseek", "parallel", "tavily", "you"], [95, 97]),
];

/// The score of a mix that gives an AI so many results; None where one of them isn't measured.
pub fn together(ids: &[&str], give: usize) -> Option<u8> {
    let (_, score) = TOGETHER.iter().find(|(set, _)| set.len() == ids.len() && set.iter().all(|id| ids.contains(id)))?;
    Some(score[(give >= 10) as usize])
}

pub fn source(id: &str) -> Option<&'static Source> {
    SOURCES.iter().find(|x| x.id == id)
}

/// One source, and what it is asked with.
#[derive(Clone, PartialEq, Eq)]
pub struct Ask {
    pub source: &'static Source,
    pub key: String,
    /// Its own address in place of the usual one; empty for the usual.
    pub address: String,
}

// a key is never printed, not even by a failed test
impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Ask({}{})", self.source.id, if self.key.is_empty() { "" } else { ", with a key" })
    }
}

/// Why a source gave nothing, and how long it asked to be left alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fail {
    pub why: Why,
    /// It refused the key or the caller: it is left alone for these seconds.
    pub rest: Option<u64>,
}

impl From<Why> for Fail {
    fn from(why: Why) -> Self {
        Fail { why, rest: None }
    }
}

impl Fail {
    /// A key turned away rests ten minutes, one out of credit an hour, one
    /// asked too often as long as it says: 30 seconds to 10 minutes, or one.
    fn status(status: u16, retry_after: Option<u64>) -> Fail {
        let (why, rest) = match status {
            401 | 403 => (Why::TurnedAway, 600),
            402 | 432 | 433 => (Why::OutOfCredit, 3600),
            429 => (Why::RateLimited, retry_after.unwrap_or(60).clamp(30, 600)),
            _ => return Why::of_status(status).into(),
        };
        Fail { why, rest: Some(rest) }
    }
}

impl Ask {
    pub fn base(&self) -> String {
        let own = self.address.trim().trim_end_matches('/');
        if own.is_empty() {
            return self.source.base.into();
        }
        for p in self.source.paths {
            if own.len() > p.len() && own.is_char_boundary(own.len() - p.len()) && own[own.len() - p.len()..].eq_ignore_ascii_case(p) {
                return own[..own.len() - p.len()].trim_end_matches('/').into();
            }
        }
        own.into()
    }

    /// Up to `n` pages for `query`.
    pub async fn search(&self, http: &Http, query: &str, n: usize) -> Result<Vec<Page>, Fail> {
        if self.key.is_empty() && !self.source.free {
            return Err(Why::NeedsKey.into());
        }
        if self.address.trim().is_empty() && self.source.needs_address {
            return Err(Why::NeedsAddress.into());
        }
        let mut pages = match remote_mcp::call_for(self, query, n) {
            Some(call) => call.run(http).await?,
            None => {
                let reply = http.send(self.request(query, n), |_| false).await?;
                let body = reply.json();
                if let Some(fail) = body.as_ref().and_then(|b| refusal(self.source.id, b, reply.status)) {
                    return Err(fail);
                }
                if !reply.ok() {
                    return Err(Fail::status(reply.status, reply.retry_after));
                }
                read(self.source.id, &body.ok_or(Why::BadReply)?)?
            }
        };
        pages.truncate(n);
        Ok(pages)
    }

    /// What it is asked, for a source with a plain web API.
    pub fn request(&self, query: &str, n: usize) -> Req {
        let (base, key) = (self.base(), self.key.as_str());
        let bearer = || if key.is_empty() { vec![] } else { vec![("authorization", format!("Bearer {key}"))] };
        let api_key = || if key.is_empty() { vec![] } else { vec![("x-api-key", key.to_string())] };
        let post = |path: &str, headers: Vec<(&'static str, String)>, body: Value| Req { method: "POST", url: format!("{base}{path}"), headers, body: Some(body) };
        let get = |url: String, headers: Vec<(&'static str, String)>, params: &[(&str, &str)]| Req {
            method: "GET",
            url: format!("{url}?{}", url::form_urlencoded::Serializer::new(String::new()).extend_pairs(params).finish()),
            headers,
            body: None,
        };
        let count = n.to_string();
        let words = || query.split_whitespace().collect::<Vec<_>>().join(" ");
        match self.source.id {
            "tavily" => post("/search", bearer(), json!({"query": query, "max_results": n, "search_depth": "basic"})),
            "brave" => {
                let token = if key.is_empty() { vec![] } else { vec![("x-subscription-token", key.into())] };
                get(format!("{base}/res/v1/web/search"), token, &[("q", &short_query(query)), ("count", &count)])
            }
            "exa" => post("/search", api_key(), json!({"query": query, "numResults": n, "contents": {"text": {"maxCharacters": PAGE_TEXT}}})),
            "firecrawl" => post("/v2/search", bearer(), json!({"query": query, "limit": n})),
            "you" if !key.is_empty() => post("/v1/search", api_key(), json!({"query": query, "count": n})),
            "you" => {
                let at = if self.address.trim().is_empty() { "https://api.you.com".into() } else { base.clone() };
                get(format!("{at}/v1/agents/search"), vec![], &[("query", &short_query(query)), ("count", &count)])
            }
            "deepseek" => post("/v1/tools/search", bearer(), json!({"query": first_chars(query, 128), "count": n})),
            "volcengine" => post("/search_api/web_search", bearer(), json!({"Query": first_chars(query, 100), "SearchType": "web", "Count": n, "Filter": {"NeedUrl": true}})),
            "wsa" => post("/SearchPro", bearer(), json!({"Query": query, "Cnt": (n.div_ceil(10) * 10).clamp(10, 50)})),
            "searxng" => get(format!("{base}/search"), bearer(), &[("q", query), ("format", "json")]),
            "anysearch" => post("/v1/search", bearer(), json!({"query": query, "max_results": n.min(10), "format": "markdown"})),
            "bocha" => post("/v1/web-search", bearer(), json!({"query": query, "count": n, "summary": false})),
            "jina" => {
                let mut h = bearer();
                h.push(("x-respond-with", "no-content".into()));
                post("/search", h, json!({"q": query, "num": n}))
            }
            "kagi" => post("/api/v1/search", bearer(), json!({"query": query, "workflow": "search", "limit": n})),
            "keenable" => {
                let mut h = api_key();
                h.push(("x-keenable-title", NAME.into())); // with no key it answers only a program that says its name
                post(if key.is_empty() { "/v1/search/public" } else { "/v1/search" }, h, json!({"query": query, "max_results": n}))
            }
            "linkup" => post("/v1/search", bearer(), json!({"q": query, "depth": "fast", "outputType": "searchResults", "maxResults": n})),
            "metaso" => post("/api/v1/search", bearer(), json!({"q": query, "scope": "webpage", "size": n, "concise": true})),
            "moonshot" | "moonshot-cn" => post("/v1/tools/search", bearer(), json!({"text_query": query, "limit": n})),
            "ollama" => post("/api/web_search", bearer(), json!({"query": query, "max_results": n.min(10)})),
            "perplexity" => post("/search", bearer(), json!({"query": query, "max_results": n, "search_type": "web"})),
            "querit" => post("/v1/search", bearer(), json!({"query": query, "count": n})),
            // the key goes in the address, which is never said
            "serpapi" => get(format!("{base}/search"), vec![], &[("engine", "google"), ("output", "json"), ("q", query), ("api_key", key)]),
            "serper" => post("/search", api_key(), json!({"q": query, "num": n})),
            "stepfun" => post("/v1/search", bearer(), json!({"query": query, "n": n})),
            "zai" => post("/api/paas/v4/web_search", bearer(), json!({"search_query": query, "search_engine": "search-prime", "count": n})),
            "zhipu" => post("/api/paas/v4/web_search", bearer(), json!({"search_query": first_chars(query, 70), "search_engine": "search_std", "search_intent": false, "count": n})),
            "search1api" => post("/search", bearer(), json!({"query": query.trim(), "search_service": "google", "max_results": n.clamp(1, 50), "crawl_results": 0})),
            "parallel" => {
                let q = words();
                post("/v1/search", api_key(), json!({"objective": q, "search_queries": [q], "mode": "fast", "advanced_settings": {"max_results": n, "excerpt_settings": {"max_chars_per_result": 4000}}}))
            }
            "tinyfish" => get(format!("{}/", base.trim_end_matches('/')), api_key(), &[("query", &words()), ("domain_type", "web")]),
            id => unreachable!("{id} is asked over MCP"),
        }
    }
}

/// A refusal some engines send inside their reply. Only known codes are said.
fn refusal(id: &str, j: &Value, status: u16) -> Option<Fail> {
    let as_status = |mapped: Option<u16>| Fail::status(mapped.unwrap_or(if status < 300 { 502 } else { status }), None);
    let number = |v: &Value| text(v).trim().parse::<i64>().ok();
    match id {
        "volcengine" => {
            let e = field(field(j, "ResponseMetadata"), "Error");
            e.is_object().then(|| {
                let code = number(field(e, "CodeN")).filter(|&c| c != 0).or_else(|| number(field(e, "Code")));
                as_status(match code {
                    Some(10401 | 10403 | 10409) => Some(403),
                    Some(10406 | 10408 | 10410 | 10412) => Some(402),
                    Some(700429) => Some(429),
                    _ => None,
                })
            })
        }
        "wsa" => {
            let code = text(field(field(field(j, "Response"), "Error"), "Code"));
            (!code.is_empty()).then(|| {
                as_status(match code.split('.').next().unwrap_or_default() {
                    "AuthFailure" | "UnauthorizedOperation" | "ResourceNotFound" => Some(403),
                    "ResourceUnavailable" | "LimitExceeded" | "ResourceInsufficient" => Some(402),
                    "RequestLimitExceeded" => Some(429),
                    _ => None,
                })
            })
        }
        "anysearch" | "bocha" | "jina" | "querit" | "zai" | "zhipu" if (200..300).contains(&status) => {
            let (name, fine): (&str, &[i64]) = match id {
                "anysearch" => ("code", &[0]),
                "querit" => ("error_code", &[200]),
                "bocha" | "jina" => ("code", &[200]),
                _ => ("code", &[0, 200]),
            };
            let bad = |v: &Value, fine: &[i64]| (!v.is_null() && number(v).is_none_or(|c| !fine.contains(&c))).then(|| number(v).map_or("?".into(), |c| c.to_string()));
            let mut code = bad(field(j, name), fine);
            if id == "jina" {
                code = bad(field(j, "status"), &[20000]).or(code);
            }
            code.map(|code| Why::Refused { code }.into())
        }
        "kagi" | "serper" if (200..300).contains(&status) => {
            let said = !field(j, "error").is_null() || id == "serper" && !field(j, "message").is_null();
            said.then(|| Why::Refused { code: "error".into() }.into())
        }
        "serpapi" if (200..300).contains(&status) => {
            let state = text(field(field(j, "search_metadata"), "status"));
            matches!(state.as_str(), "Error" | "Processing" | "Queued").then(|| Why::Refused { code: state }.into())
        }
        _ => None,
    }
}

/// The pages in a reply, in its order.
pub fn read(id: &str, j: &Value) -> Result<Vec<Page>, Why> {
    let list = |v: &Value| v.as_array().cloned().ok_or(Why::BadReply);
    // nothing found, for one that leaves the list out then
    let some = |v: &Value| if v.is_null() { Ok(vec![]) } else { list(v) };
    let page = |h: &Value, title: &[&str], url: &[&str], body: &[&str], age: &[&str]| Page::new(&first_of(h, title), &first_of(h, url), &first_of(h, body), &first_of(h, age));
    let results = |v: Value| {
        let rows = v.as_array().cloned().unwrap_or_default();
        rows.iter().filter_map(|h| page(h, &["title"], &["url"], &["content", "summary", "text", "description", "markdown", "snippet"], &["date", "publishedDate", "published_date", "page_age", "age"])).collect()
    };
    let rows = |rows: Vec<Value>, title: &[&str], url: &[&str], body: &[&str], age: &[&str]| rows.iter().filter_map(|h| page(h, title, url, body, age)).collect::<Vec<_>>();
    Ok(match id {
        "tavily" | "exa" | "deepseek" | "searxng" => results(field(j, "results").clone()),
        "brave" => results(field(field(j, "web"), "results").clone()),
        "firecrawl" => {
            let d = field(j, "data"); // {web: […]} on v2, […] on v1
            results(if d.is_array() { d.clone() } else { field(d, "web").clone() })
        }
        "you" => {
            let r = field(j, "results");
            if !r.is_object() {
                return Err(Why::BadReply);
            }
            let hits = ["web", "news"].iter().flat_map(|k| field(r, k).as_array().cloned().unwrap_or_default());
            hits.filter_map(|h| {
                let said = field(&h, "snippets").as_array().map(|a| a.iter().map(text).collect::<Vec<_>>().join(" ")).unwrap_or_default();
                let said = if said.is_empty() { text(field(&h, "description")) } else { said };
                Page::new(&text(field(&h, "title")), &text(field(&h, "url")), &said, &text(field(&h, "page_age")))
            })
            .collect()
        }
        "volcengine" => {
            let r = field(j, "Result");
            if !r.is_object() {
                return Err(Why::BadReply);
            }
            let hits = field(r, "WebResults").as_array().cloned().unwrap_or_default();
            hits.iter()
                .filter_map(|h| {
                    let summary = text(field(h, "Summary"));
                    let said = if summary.trim().is_empty() { text(field(h, "Snippet")) } else { summary };
                    let age = text(field(h, "PublishTime"));
                    // its time for a page it has none for
                    let age = if age.starts_with("1970-01-01") { String::new() } else { age };
                    Page::new(&text(field(h, "Title")), &text(field(h, "Url")), &said, &age)
                })
                .collect()
        }
        "wsa" => {
            let hits = list(field(field(j, "Response"), "Pages"))?;
            hits.iter()
                .filter_map(|p| {
                    let h = match p {
                        Value::String(s) => serde_json::from_str(s).ok()?,
                        other => other.clone(),
                    };
                    let title = text(field(&h, "title"));
                    let mut said = text(field(&h, "passage"));
                    // a passage that is only its title says less than its content
                    if plain(&said).is_empty() || plain(&said) == plain(&title) {
                        let content = text(field(&h, "content"));
                        if !plain(&content).is_empty() {
                            said = content;
                        }
                    }
                    Page::new(&title, &text(field(&h, "url")), &said, &text(field(&h, "date")))
                })
                .collect()
        }
        "anysearch" => rows(list(field(field(j, "data"), "results"))?, &["title"], &["url"], &["content", "snippet"], &[]),
        "bocha" => {
            let d = field(j, "data");
            if !d.is_object() {
                return Err(Why::BadReply);
            }
            let web = field(d, "webPages");
            if web.is_null() { vec![] } else { rows(list(field(web, "value"))?, &["name"], &["url"], &["snippet"], &["datePublished", "dateLastCrawled"]) }
        }
        "jina" => rows(list(field(j, "data"))?, &["title"], &["url"], &["description"], &["publishedTime"]),
        "kagi" => {
            let d = field(j, "data");
            if !d.is_object() {
                return Err(Why::BadReply);
            }
            rows(some(field(d, "search"))?, &["title"], &["url"], &["snippet"], &["time"])
        }
        "keenable" => rows(list(field(j, "results"))?, &["title"], &["url"], &["snippet", "description"], &["published_at"]),
        "linkup" => {
            let mut hits = list(field(j, "results"))?;
            hits.retain(|h| field(h, "type") != "image"); // an image has no page to open
            rows(hits, &["name"], &["url"], &["content"], &[])
        }
        "metaso" => {
            let hits = ["webpages", "results", "papers", "documents", "data"].iter().map(|k| field(j, k)).find(|v| !v.is_null()).unwrap_or(&Value::Null);
            rows(some(hits)?, &["title"], &["link", "url"], &["snippet", "content"], &["date"])
        }
        "moonshot" | "moonshot-cn" => rows(some(field(j, "search_results"))?, &["title"], &["url"], &["snippet"], &["date"]),
        "ollama" => rows(list(field(j, "results"))?, &["title"], &["url"], &["content"], &[]),
        "perplexity" => rows(list(field(j, "results"))?, &["title"], &["url"], &["snippet"], &["date", "last_updated"]),
        "querit" => some(field(field(j, "results"), "result"))?
            .iter()
            .filter_map(|h| {
                let said = first_of(h, &["snippet"]);
                let said = if said.is_empty() { field(h, "sentence").as_array().map(|a| a.iter().map(text).collect::<Vec<_>>().join(" ")).unwrap_or_default() } else { said };
                Page::new(&text(field(h, "title")), &text(field(h, "url")), &said, &text(field(h, "page_age")))
            })
            .collect(),
        "serpapi" => rows(some(field(j, "organic_results"))?, &["title"], &["link"], &["snippet"], &["date"]),
        "serper" => rows(some(field(j, "organic"))?, &["title"], &["link"], &["snippet"], &["date"]),
        "stepfun" => rows(list(field(j, "results"))?, &["title"], &["url"], &["snippet", "content"], &["time"]),
        "zai" | "zhipu" => rows(list(field(j, "search_result"))?, &["title"], &["link"], &["content"], &["publish_date"]),
        "search1api" => rows(list(field(j, "results"))?, &["title"], &["link"], &["snippet"], &["published_date"]),
        "tinyfish" => rows(list(field(j, "results"))?, &["title"], &["url"], &["snippet"], &["date"]),
        "parallel" => list(field(j, "results"))?
            .iter()
            .filter_map(|h| {
                let said = field(h, "excerpts").as_array().map(|a| a.iter().map(text).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")).unwrap_or_default();
                Page::new(&text(field(h, "title")), &text(field(h, "url")), &said, &text(field(h, "publish_date")))
            })
            .collect(),
        // the two programming plans, whose reply is unwrapped by remote_mcp
        _ => rows(list(field(j, "results"))?, &["title"], &["link", "url"], &["content", "snippet"], &["publish_date"]),
    })
}

pub(crate) fn status_fail(status: u16, retry_after: Option<u64>) -> Fail {
    Fail::status(status, retry_after)
}
