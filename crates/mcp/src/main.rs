//! The search program an AI client starts for a session: MCP over standard
//! input and output, with one tool. Settings are read anew for every search.

use mixed_search_core::{
    config::{NAME, Store, plan},
    http::Http,
    mix::{MOST, Mixed, Rests, search},
};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::OnceLock};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, stdin, stdout},
    sync::mpsc,
    task::{AbortHandle, LocalSet, spawn_local},
};

const PROTOCOLS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const TOOL: &str = "web_search";
const ABOUT: &str = "Search the web. Several search engines are asked at once, one of them strong in Chinese, and their results are merged with duplicates removed. Use it for anything current, or that you need a source for. To read a page in full, open its address with your own page-reading tool.";

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Some(arg) = std::env::args().nth(1) {
        match arg.as_str() {
            "--version" | "-V" => println!("{NAME} {}", env!("CARGO_PKG_VERSION")),
            _ => eprintln!("{NAME}: started by an AI client, which talks MCP to it over standard input"),
        }
        return;
    }
    LocalSet::new().run_until(serve()).await;
}

async fn serve() {
    let (say, mut said) = mpsc::unbounded_channel::<Value>();
    let writer = spawn_local(async move {
        let mut out = stdout();
        while let Some(message) = said.recv().await {
            if out.write_all(format!("{message}\n").as_bytes()).await.is_err() || out.flush().await.is_err() {
                break; // nobody listens any more
            }
        }
    });
    // searches under way, by the id they were asked with, so a client can call one off
    let running: Rc<RefCell<HashMap<String, AbortHandle>>> = Rc::default();
    let rests = Rests::default();
    let mut lines = BufReader::new(stdin()).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            let _ = say.send(error(Value::Null, -32700, "not JSON"));
            continue;
        };
        let (method, params, id) = (message["method"].as_str().unwrap_or_default().to_string(), message["params"].clone(), message.get("id").cloned());
        let Some(id) = id else {
            if method == "notifications/cancelled"
                && let Some(task) = running.borrow_mut().remove(&params["requestId"].to_string())
            {
                task.abort();
            }
            continue;
        };
        match method.as_str() {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                let protocol = if PROTOCOLS.contains(&asked) { asked } else { PROTOCOLS[0] };
                let _ = say.send(json!({"jsonrpc": "2.0", "id": id, "result": {
                    "protocolVersion": protocol,
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": NAME, "title": "Mixed Search", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": "web_search is this computer's web search. Use it for every web search, in any language.",
                }}));
            }
            "ping" => drop(say.send(json!({"jsonrpc": "2.0", "id": id, "result": {}}))),
            "tools/list" => drop(say.send(json!({"jsonrpc": "2.0", "id": id, "result": {"tools": [tool()]}}))),
            "tools/call" if params["name"] != TOOL => drop(say.send(error(id, -32602, "no such tool"))),
            "tools/call" => {
                let args = &params["arguments"];
                let query = args["query"].as_str().map(str::trim).unwrap_or_default().to_string();
                if query.is_empty() {
                    let _ = say.send(error(id, -32602, "query is missing"));
                    continue;
                }
                let count = args["count"].as_f64().filter(|c| *c >= 1.0).map(|c| c as usize);
                let (say, rests, done, key) = (say.clone(), rests.clone(), running.clone(), id.to_string());
                let task = spawn_local(async move {
                    // the client's first search pays for the network, not its start
                    static HTTP: OnceLock<Http> = OnceLock::new();
                    let store = Store::default();
                    let plan = plan(&store.settings(), &store.keys());
                    let got = search(HTTP.get_or_init(Http::default), &rests, &plan, &query, count).await;
                    let _ = say.send(json!({"jsonrpc": "2.0", "id": id, "result": answer(&got)}));
                    done.borrow_mut().remove(&id.to_string());
                });
                running.borrow_mut().insert(key, task.abort_handle());
            }
            _ => drop(say.send(error(id, -32601, "no such method"))),
        }
    }
    // the client is gone: what is under way has nobody to answer
    drop(say);
    running.borrow_mut().drain().for_each(|(_, task)| task.abort());
    let _ = writer.await;
}

fn tool() -> Value {
    json!({
        "name": TOOL,
        "title": "Web search",
        "description": ABOUT,
        "inputSchema": {
            "type": "object",
            "properties": {
                "query": {"type": "string", "description": "What to search for, in the language its best sources are in"},
                "count": {"type": "integer", "minimum": 1, "maximum": MOST, "description": "How many results in all. Leave it out unless more are needed"},
            },
            "required": ["query"],
        },
        "annotations": {"readOnlyHint": true, "openWorldHint": true},
    })
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// The results as text a model reads: title, address, date and what the page says.
fn answer(got: &Mixed) -> Value {
    let failed: Vec<String> = got.asked.iter().filter_map(|a| Some(format!("{}: {}", a.id, a.why.as_ref()?.en()))).collect();
    let mut text = String::new();
    for (i, hit) in got.hits[..got.kept].iter().enumerate() {
        let p = &hit.page;
        text += &format!("{}. {}\n{}\n", i + 1, p.title, p.url);
        if !p.age.is_empty() {
            text += &format!("Date: {}\n", p.age);
        }
        if !p.text.is_empty() {
            text += &format!("{}\n", p.text);
        }
        text.push('\n');
    }
    if got.hits.is_empty() {
        text = if failed.is_empty() { "Nothing was found.".into() } else { format!("The search failed. {}", failed.join("; ")) };
    }
    json!({"content": [{"type": "text", "text": text.trim_end()}], "isError": got.hits.is_empty() && !failed.is_empty()})
}
