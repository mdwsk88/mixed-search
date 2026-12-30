//! The AI clients on this computer, and putting the search into their settings.
//!
//! Only our own entry is touched: comments, order and spacing of the rest stay
//! as they were, and the file as it was is kept first. Turning a client's
//! built-in search off is undone the same way.

use crate::config::{NAME, Settings, Store, write_whole};
use jsonc_parser::{
    ParseOptions,
    cst::{CstInputValue, CstObject, CstRootNode},
    json,
};
use serde::Serialize;
use std::{
    env, fmt, fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use toml_edit::{Array, DocumentMut, Item, Table, value};

/// Where a client's files are: under the user's own folder, or the one apps keep theirs in.
#[derive(Clone, Copy, Debug)]
enum At {
    Home(&'static str),
    Support(&'static str),
}
use At::{Home, Support};

/// How a client writes a search program down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    /// {command, args}
    Plain,
    /// {type: "stdio", command, args}
    Stdio,
    /// The same, under servers: VS Code's own name for the list
    Servers,
    /// {type: "local", command: […]}, under mcp or, where it is there, mcp.servers
    OpenCode,
    /// {type: "local", command, args, tools: ["*"]}
    Copilot,
    /// [mcp_servers.name] in TOML
    Codex,
}

struct Known {
    id: &'static str,
    name: &'static str,
    file: At,
    /// A second set of settings the client may have: written along where it is there.
    also: Option<At>,
    /// What shows that the client is here.
    marks: &'static [At],
    entry: Entry,
}

const fn known(id: &'static str, name: &'static str, file: At, marks: &'static [At], entry: Entry) -> Known {
    Known { id, name, file, also: None, marks, entry }
}

static KNOWN: [Known; 16] = [
    known("claude-code", "Claude Code", Home(".claude.json"), &[Home(".claude.json"), Home(".claude")], Entry::Stdio),
    known("codex", "Codex", Home(".codex/config.toml"), &[Home(".codex")], Entry::Codex),
    Known {
        // with a model gateway of the user's own
        also: Some(Support("Claude-3p/claude_desktop_config.json")),
        ..known("claude-desktop", "Claude Desktop", Support("Claude/claude_desktop_config.json"), &[Support("Claude")], Entry::Plain)
    },
    known("cursor", "Cursor", Home(".cursor/mcp.json"), &[Home(".cursor")], Entry::Plain),
    known("antigravity", "Antigravity", Home(".gemini/config/mcp_config.json"), &[Home(".gemini/config"), Home(".gemini/antigravity")], Entry::Plain),
    known("opencode", "OpenCode", Home(".config/opencode/opencode.jsonc"), &[Home(".config/opencode")], Entry::OpenCode),
    known("kimi-code", "Kimi Code", Home(".kimi-code/mcp.json"), &[Home(".kimi-code")], Entry::Plain),
    known("workbuddy", "WorkBuddy", Home(".workbuddy/mcp.json"), &[Home(".workbuddy")], Entry::Plain),
    known("gemini-cli", "Gemini CLI", Home(".gemini/settings.json"), &[Home(".gemini/settings.json")], Entry::Plain),
    known("copilot-cli", "GitHub Copilot CLI", Home(".copilot/mcp-config.json"), &[Home(".copilot")], Entry::Copilot),
    known("vscode", "VS Code", Support("Code/User/mcp.json"), &[Support("Code/User")], Entry::Servers),
    known("windsurf", "Windsurf", Home(".codeium/windsurf/mcp_config.json"), &[Home(".codeium/windsurf")], Entry::Plain),
    known("devin", "Devin", Home(".config/devin/mcp_config.json"), &[Home(".config/devin")], Entry::Plain),
    known("kiro", "Kiro", Home(".kiro/settings/mcp.json"), &[Home(".kiro")], Entry::Plain),
    known("droid", "Factory Droid", Home(".factory/mcp.json"), &[Home(".factory")], Entry::Stdio),
    known("junie", "Junie", Home(".junie/mcp/mcp.json"), &[Home(".junie")], Entry::Plain),
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Client {
    pub id: &'static str,
    pub name: &'static str,
    /// Its settings file, as the user would write it.
    pub file: String,
    pub connected: bool,
    /// Whether its built-in search is off; None for one we can't turn it off in.
    pub quiet: Option<bool>,
    /// Its settings can't be read: they aren't touched.
    pub broken: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    Unknown,
    /// The settings file isn't one we can read: it is left alone.
    Unreadable(String),
    Write(String),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Unknown => f.write_str("不认识这个客户端"),
            Problem::Unreadable(file) => write!(f, "{file} 里有读不懂的地方，没有改动它"),
            Problem::Write(why) => write!(f, "没能写入配置文件：{why}"),
        }
    }
}

/// The folders clients keep their files under.
#[derive(Clone, Debug)]
pub struct Homes {
    pub home: PathBuf,
    pub support: PathBuf,
}

impl Default for Homes {
    fn default() -> Self {
        let home = env::home_dir().unwrap_or_default();
        let support = if cfg!(target_os = "macos") {
            home.join("Library/Application Support")
        } else if cfg!(windows) {
            env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home.join("AppData/Roaming"))
        } else {
            home.join(".config")
        };
        Homes { home, support }
    }
}

impl Homes {
    /// Everything under one folder: for tests.
    pub fn under(dir: &Path) -> Homes {
        Homes { home: dir.into(), support: dir.join("Library/Application Support") }
    }
    fn path(&self, at: At) -> PathBuf {
        match at {
            Home(p) => self.home.join(p),
            Support(p) => self.support.join(p),
        }
    }
    fn file(&self, k: &Known) -> PathBuf {
        let file = self.path(k.file);
        // OpenCode reads opencode.json too, and may have only that one
        let json = file.with_extension("json");
        if k.entry == Entry::OpenCode && !file.exists() && json.exists() { json } else { file }
    }
    fn said(&self, path: &Path) -> String {
        path.strip_prefix(&self.home).map_or_else(|_| path.display().to_string(), |p| format!("~/{}", p.display()))
    }
}

/// The clients found, in the order of the list.
pub fn found(homes: &Homes, store: &Store) -> Vec<Client> {
    let program = store.program();
    KNOWN
        .iter()
        .filter(|k| k.marks.iter().any(|&m| homes.path(m).exists()))
        .map(|k| {
            let file = homes.file(k);
            let connected = connected(k, &file, &program);
            Client { id: k.id, name: k.name, file: homes.said(&file), connected: connected == Ok(true), quiet: quiet(k.id, homes), broken: connected.is_err() }
        })
        .collect()
}

fn known_as(id: &str) -> Result<&'static Known, Problem> {
    KNOWN.iter().find(|k| k.id == id).ok_or(Problem::Unknown)
}

/// Puts the search in, or takes it out.
pub fn connect(id: &str, on: bool, homes: &Homes, store: &Store) -> Result<(), Problem> {
    let k = known_as(id)?;
    let program = store.program().display().to_string();
    let program = on.then_some(&program);
    let put = |copies: &str, file: &Path| change(copies, file, homes, store, |before| if k.entry == Entry::Codex { in_toml(before, program) } else { in_json(before, k.entry, program) });
    put(id, &homes.file(k))?;
    match k.also.map(|f| homes.path(f)).filter(|f| f.exists()) {
        Some(second) => put(&format!("{id}-2"), &second),
        None => Ok(()),
    }
}

fn connected(k: &Known, file: &Path, program: &Path) -> Result<bool, Problem> {
    let text = read(file)?;
    let program = program.display().to_string();
    let bad = || Problem::Unreadable(String::new());
    if k.entry == Entry::Codex {
        let doc: DocumentMut = text.parse().map_err(|_| bad())?;
        return Ok(doc.get("mcp_servers").and_then(|s| s.get(NAME)).and_then(|e| e.get("command")).and_then(Item::as_str) == Some(&program));
    }
    let Some(root) = root(&text).ok_or_else(bad)?.object_value() else { return if text.trim().is_empty() { Ok(false) } else { Err(bad()) } };
    let entry = map(&root, k.entry, false).and_then(|m| m.object_value(NAME)).and_then(|e| e.to_serde_value());
    Ok(entry.is_some_and(|e| {
        let command = &e["command"];
        e["disabled"] != true && e["enabled"] != false && (command == program.as_str() || command[0] == program.as_str())
    }))
}

// ---- JSON, with or without comments -------------------------------------------

fn root(text: &str) -> Option<CstRootNode> {
    CstRootNode::parse(text, &ParseOptions::default()).ok()
}

/// The object a client lists its search programs in.
fn map(root: &CstObject, entry: Entry, make: bool) -> Option<CstObject> {
    let get = |o: &CstObject, name: &str| if make { o.object_value_or_create(name) } else { o.object_value(name) };
    match entry {
        Entry::OpenCode => {
            let mcp = get(root, "mcp")?;
            // its newer form, and not a search program that is called "servers"
            let servers = mcp.object_value("servers").filter(|s| s.get("command").is_none() && s.get("url").is_none());
            Some(servers.unwrap_or(mcp))
        }
        Entry::Servers => get(root, "servers"),
        _ => get(root, "mcpServers"),
    }
}

/// None for a file that isn't an object, or has something else where the list belongs.
fn in_json(text: &str, entry: Entry, program: Option<&String>) -> Option<String> {
    let parsed = root(if text.trim().is_empty() { "{}\n" } else { text })?;
    let object = parsed.object_value()?;
    if let Some(program) = program {
        let program = program.clone();
        let ours: CstInputValue = match entry {
            Entry::Plain => json!({ "command": program, "args": [] }),
            Entry::Stdio | Entry::Servers => json!({ "type": "stdio", "command": program, "args": [] }),
            Entry::OpenCode => json!({ "type": "local", "command": [program] }),
            Entry::Copilot => json!({ "type": "local", "command": program, "args": [], "tools": ["*"] }),
            Entry::Codex => return None,
        };
        let list = map(&object, entry, true)?;
        match list.get(NAME) {
            Some(old) => old.set_value(ours),
            None => {
                list.append(NAME, ours);
            }
        }
    } else if let Some(old) = map(&object, entry, false).and_then(|m| m.get(NAME)) {
        old.remove();
    }
    Some(parsed.to_string())
}

// ---- Codex's TOML ---------------------------------------------------------------

fn in_toml(text: &str, program: Option<&String>) -> Option<String> {
    let mut doc: DocumentMut = text.parse().ok()?;
    if let Some(program) = program {
        let servers = doc.entry("mcp_servers").or_insert_with(|| {
            let mut t = Table::new();
            t.set_implicit(true); // no empty [mcp_servers] line of its own
            Item::Table(t)
        });
        let mut ours = Table::new();
        ours["command"] = value(program.as_str());
        ours["args"] = value(Array::new());
        servers.as_table_like_mut()?.insert(NAME, Item::Table(ours));
    } else if let Some(servers) = doc.get_mut("mcp_servers").and_then(Item::as_table_like_mut) {
        servers.remove(NAME);
    }
    Some(doc.to_string())
}

// ---- their built-in search --------------------------------------------------------

const WEB_SEARCH: &str = "WebSearch";

fn quiet(id: &str, homes: &Homes) -> Option<bool> {
    match id {
        "claude-code" => {
            let text = read(&homes.path(Home(".claude/settings.json"))).ok()?;
            let deny = root(&text)?.object_value().and_then(|o| o.object_value("permissions")?.array_value("deny"));
            Some(deny.is_some_and(|d| d.elements().iter().any(|e| e.to_serde_value().is_some_and(|v| v == WEB_SEARCH))))
        }
        "codex" => {
            let doc: DocumentMut = read(&homes.path(Home(".codex/config.toml"))).ok()?.parse().ok()?;
            Some(doc.get("web_search").and_then(Item::as_str) == Some("disabled"))
        }
        _ => None,
    }
}

/// Turns a client's built-in search off, or back to what it was. Nothing to do
/// for a client without that setting.
pub fn hush(id: &str, off: bool, homes: &Homes, store: &Store, settings: &mut Settings) -> Result<(), Problem> {
    if quiet(id, homes).is_none_or(|now| now == off) {
        settings.quieted.remove(id).filter(|_| off).map(|was| settings.quieted.insert(id.into(), was));
        return Ok(());
    }
    let was = settings.quieted.get(id).cloned().flatten();
    let mut had = None;
    if id == "codex" {
        change(id, &homes.path(Home(".codex/config.toml")), homes, store, |before| {
            let mut doc: DocumentMut = before.parse().ok()?;
            had = doc.get("web_search").and_then(Item::as_str).map(String::from);
            match (off, &was) {
                (true, _) => doc["web_search"] = value("disabled"),
                (false, Some(was)) => doc["web_search"] = value(was),
                (false, None) => drop(doc.remove("web_search")),
            }
            Some(doc.to_string())
        })?;
    } else {
        change(id, &homes.path(Home(".claude/settings.json")), homes, store, |before| {
            let parsed = root(if before.trim().is_empty() { "{}\n" } else { before })?;
            let deny = parsed.object_value()?.object_value_or_create("permissions")?.array_value_or_create("deny")?;
            if off {
                deny.append(json!("WebSearch"));
            } else {
                deny.elements().into_iter().filter(|e| e.to_serde_value().is_some_and(|v| v == WEB_SEARCH)).for_each(|e| e.remove());
            }
            Some(parsed.to_string())
        })?;
    }
    if off { settings.quieted.insert(id.into(), had) } else { settings.quieted.remove(id) };
    Ok(())
}

// ---- files --------------------------------------------------------------------------

fn read(file: &Path) -> Result<String, Problem> {
    match fs::read_to_string(file) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(_) => Err(Problem::Unreadable(file.display().to_string())),
    }
}

/// Copies of a client's file kept, the oldest given up first.
const COPIES: usize = 5;

/// Changes a client's file by what `to` makes of its text; None from it means that
/// it can't be read. The client may write it at the same moment: then once more.
fn change(id: &str, file: &Path, homes: &Homes, store: &Store, mut to: impl FnMut(&str) -> Option<String>) -> Result<(), Problem> {
    let mut before = read(file)?;
    for _ in 0..5 {
        let after = to(&before).ok_or_else(|| Problem::Unreadable(homes.said(file)))?;
        if before == after {
            return Ok(());
        }
        keep_copy(id, file, &before, store)?;
        let now = read(file)?;
        if now == before {
            return write_whole(file, after.as_bytes(), false).map_err(|e| Problem::Write(e.kind().to_string()));
        }
        before = now;
    }
    Err(Problem::Write("它一直在改这个文件，过一会儿再试".into()))
}

/// Keeps the file as it is, and makes its folder.
fn keep_copy(id: &str, file: &Path, before: &str, store: &Store) -> Result<(), Problem> {
    let go = || -> std::io::Result<()> {
        if !before.is_empty() {
            let dir = store.dir().join("backups").join(id);
            fs::create_dir_all(&dir)?;
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            // these files can hold keys of other programs: the user's alone
            write_whole(&dir.join(format!("{now}-{name}")), before.as_bytes(), true)?;
            let mut kept: Vec<PathBuf> = fs::read_dir(&dir)?.flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(&*name)).collect();
            kept.sort();
            kept.iter().rev().skip(COPIES).for_each(|p| drop(fs::remove_file(p)));
        }
        file.parent().map_or(Ok(()), fs::create_dir_all)
    };
    go().map_err(|e| Problem::Write(e.kind().to_string()))
}
