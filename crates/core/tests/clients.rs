//! Putting the search into clients' settings, in a folder made up for it.

use mixed_search_core::{
    clients::{Client, Homes, Problem, connect, found, hush},
    config::{Settings, Store},
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

struct Desk {
    dir: PathBuf,
    homes: Homes,
    store: Store,
}

impl Desk {
    fn new(files: &[(&str, &str)]) -> Desk {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("mixed-search-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        for (f, text) in files {
            let f = dir.join(f);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, text).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        Desk { homes: Homes::under(&dir), store: Store::at(dir.join("ours")), dir }
    }
    fn text(&self, f: &str) -> String {
        fs::read_to_string(self.dir.join(f)).unwrap()
    }
    fn client(&self, id: &str) -> Client {
        found(&self.homes, &self.store).into_iter().find(|c| c.id == id).unwrap()
    }
    fn set(&self, id: &str, on: bool) {
        connect(id, on, &self.homes, &self.store).unwrap();
        assert_eq!(self.client(id).connected, on, "{id}");
    }
    fn program(&self) -> String {
        self.store.program().display().to_string()
    }
}
impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn only_our_entry_comes_and_goes() {
    // comments, a trailing comma, four spaces, a key that looks like ours
    let cursor = "{\n    // mine\n    \"mcpServers\": {\n        \"mixed\": { \"url\": \"https://x\" }, // keep\n    },\n    \"other\": [1,2 ,3]\n}\n";
    let codex = "model = \"gpt\" # best\n\n[mcp_servers.docs]\nurl = \"https://x\"\n\n[tui]\ntheme = \"dark\"\n";
    let opencode = "{\n  \"$schema\": \"https://opencode.ai/config.json\",\n  \"mcp\": {\n    \"servers\": {\n      \"neo\": { \"type\": \"remote\", \"url\": \"http://127.0.0.1\" }\n    }\n  }\n}";
    let d = Desk::new(&[(".cursor/mcp.json", cursor), (".codex/config.toml", codex), (".config/opencode/opencode.jsonc", opencode)]);
    for (id, file, before) in [("cursor", ".cursor/mcp.json", cursor), ("codex", ".codex/config.toml", codex), ("opencode", ".config/opencode/opencode.jsonc", opencode)] {
        assert!(!d.client(id).connected);
        d.set(id, true);
        let with = d.text(file);
        assert!(with.contains("mixed-search") && with.contains(&d.program()), "{with}");
        for line in before.lines().filter(|l| l.trim().len() > 3) {
            assert!(with.contains(line.trim_end_matches(',')), "{id} lost {line:?}:\n{with}");
        }
        d.set(id, true); // again: nothing changes
        assert_eq!(d.text(file), with);
        d.set(id, false);
        let strip = |s: &str| s.replace([' ', '\n', ','], "");
        assert_eq!(strip(&d.text(file)), strip(before), "{id}:\n{}", d.text(file));
    }
    assert!(d.text(".config/opencode/opencode.jsonc").contains("\"servers\""));
}

#[test]
fn every_client_is_written_the_way_it_reads() {
    let d = Desk::new(&[
        (".claude.json", "{\"numStartups\": 5}"),
        ("Library/Application Support/Claude/claude_desktop_config.json", "{}"),
        ("Library/Application Support/Claude-3p/claude_desktop_config.json", "{\"preferences\": {}}"),
        ("Library/Application Support/Code/User/settings.json", "{}"),
        (".copilot/config.json", "{}"),
        (".codex/auth.json", "{}"),
        (".config/opencode/opencode.json", "{\"mcp\": {}}"),
        (".kimi-code/mcp.json", ""),
    ]);
    let ids: Vec<&str> = found(&d.homes, &d.store).iter().map(|c| c.id).collect();
    assert_eq!(ids, ["claude-code", "codex", "claude-desktop", "opencode", "kimi-code", "copilot-cli", "vscode"]);
    ids.iter().for_each(|id| d.set(id, true));
    let json = |f: &str| serde_json::from_str::<serde_json::Value>(&d.text(f)).unwrap();
    let p = d.program();
    assert_eq!(json(".claude.json"), serde_json::json!({"numStartups": 5, "mcpServers": {"mixed-search": {"type": "stdio", "command": p, "args": []}}}));
    for which in ["Claude", "Claude-3p"] {
        assert_eq!(json(&format!("Library/Application Support/{which}/claude_desktop_config.json"))["mcpServers"]["mixed-search"], serde_json::json!({"command": p, "args": []}));
    }
    assert_eq!(json("Library/Application Support/Code/User/mcp.json"), serde_json::json!({"servers": {"mixed-search": {"type": "stdio", "command": p, "args": []}}}));
    assert_eq!(json(".copilot/mcp-config.json")["mcpServers"]["mixed-search"], serde_json::json!({"type": "local", "command": p, "args": [], "tools": ["*"]}));
    assert_eq!(json(".config/opencode/opencode.json")["mcp"]["mixed-search"], serde_json::json!({"type": "local", "command": [p]}));
    let toml = d.text(".codex/config.toml");
    assert!(toml.starts_with("[mcp_servers.mixed-search]\ncommand = "), "{toml}");
    assert_eq!(d.client("opencode").file, "~/.config/opencode/opencode.json");
    d.set("claude-desktop", false);
    assert_eq!(json("Library/Application Support/Claude-3p/claude_desktop_config.json")["mcpServers"], serde_json::json!({}));
}

#[test]
fn a_file_that_cant_be_read_is_left_alone() {
    let d = Desk::new(&[(".cursor/mcp.json", "{ \"mcpServers\": { oops"), (".codex/config.toml", "= broken"), (".kimi-code/mcp.json", "[1]"), (".kiro/settings/mcp.json", "{\"mcpServers\": 7}")]);
    for (id, f) in [("cursor", ".cursor/mcp.json"), ("codex", ".codex/config.toml"), ("kimi-code", ".kimi-code/mcp.json"), ("kiro", ".kiro/settings/mcp.json")] {
        let before = d.text(f);
        let got = connect(id, true, &d.homes, &d.store);
        assert!(matches!(&got, Err(Problem::Unreadable(said)) if said == &format!("~/{f}")), "{id}: {got:?}");
        assert_eq!(d.text(f), before);
    }
    assert!(d.client("cursor").broken && d.client("codex").broken && !d.client("cursor").connected);
    assert_eq!(connect("nobody", true, &d.homes, &d.store), Err(Problem::Unknown));
}

#[test]
fn an_entry_that_is_off_or_starts_something_else_isnt_connected() {
    let d = Desk::new(&[(".workbuddy/mcp.json", ""), (".cursor/mcp.json", r#"{"mcpServers": {"mixed-search": {"command": "/elsewhere/mixed-search-mcp"}}}"#)]);
    fs::write(d.dir.join(".workbuddy/mcp.json"), serde_json::json!({"mcpServers": {"mixed-search": {"command": d.program(), "disabled": true}}}).to_string()).unwrap();
    assert!(!d.client("workbuddy").connected && !d.client("cursor").connected);
    d.set("workbuddy", true);
    d.set("cursor", true);
}

#[test]
fn the_built_in_search_goes_off_and_comes_back() {
    let claude = "{\n  \"permissions\": {\n    \"allow\": [\"Bash(ls)\"],\n    \"deny\": [\"Read(./.env)\"]\n  },\n  \"model\": \"opus\"\n}\n";
    let d = Desk::new(&[(".claude/settings.json", claude), (".codex/config.toml", "model = \"x\"\nweb_search = \"live\" # fresh\n\n[tui]\na = 1\n")]);
    let mut s = Settings::default();
    for id in ["claude-code", "codex"] {
        assert_eq!(d.client(id).quiet, Some(false));
        hush(id, true, &d.homes, &d.store, &mut s).unwrap();
        assert_eq!(d.client(id).quiet, Some(true));
        hush(id, true, &d.homes, &d.store, &mut s).unwrap();
    }
    assert_eq!(serde_json::from_str::<serde_json::Value>(&d.text(".claude/settings.json")).unwrap()["permissions"]["deny"], serde_json::json!(["Read(./.env)", "WebSearch"]));
    assert!(d.text(".codex/config.toml").contains("web_search = \"disabled\""));
    assert_eq!(s.quieted.get("codex"), Some(&Some("live".to_string())));
    for id in ["claude-code", "codex"] {
        hush(id, false, &d.homes, &d.store, &mut s).unwrap();
    }
    assert_eq!(serde_json::from_str::<serde_json::Value>(&d.text(".claude/settings.json")).unwrap(), serde_json::from_str::<serde_json::Value>(claude).unwrap());
    assert!(d.text(".codex/config.toml").contains("web_search = \"live\"") && s.quieted.is_empty());
    // where nothing was set, nothing is left
    let e = Desk::new(&[(".codex/config.toml", "model = \"x\"\n"), (".claude.json", "{}")]);
    hush("codex", true, &e.homes, &e.store, &mut s).unwrap();
    hush("codex", false, &e.homes, &e.store, &mut s).unwrap();
    assert_eq!(e.text(".codex/config.toml"), "model = \"x\"\n");
    hush("claude-code", true, &e.homes, &e.store, &mut s).unwrap();
    assert_eq!(e.client("claude-code").quiet, Some(true));
    assert_eq!(e.client("codex").quiet, Some(false));
}

#[cfg(unix)]
#[test]
fn files_keep_their_mode_and_links_and_a_copy_is_kept() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let d = Desk::new(&[("dotfiles/cursor.json", "{}"), (".kiro/settings/mcp.json", "{\"a\": 1}")]);
    fs::create_dir_all(d.dir.join(".cursor")).unwrap();
    std::os::unix::fs::symlink(d.dir.join("dotfiles/cursor.json"), d.dir.join(".cursor/mcp.json")).unwrap();
    fs::set_permissions(d.dir.join("dotfiles/cursor.json"), fs::Permissions::from_mode(0o644)).unwrap();
    fs::set_permissions(d.dir.join(".kiro/settings/mcp.json"), fs::Permissions::from_mode(0o600)).unwrap();
    d.set("cursor", true);
    d.set("kiro", true);
    assert!(fs::symlink_metadata(d.dir.join(".cursor/mcp.json")).unwrap().is_symlink() && d.text("dotfiles/cursor.json").contains("mixed-search"));
    assert_eq!((mode(&d.dir.join("dotfiles/cursor.json")), mode(&d.dir.join(".kiro/settings/mcp.json"))), (0o644, 0o600));
    let copies = |id: &str| fs::read_dir(d.store.dir().join("backups").join(id)).unwrap().map(|e| e.unwrap().path()).collect::<Vec<_>>();
    assert_eq!(fs::read_to_string(&copies("kiro")[0]).unwrap(), "{\"a\": 1}");
    assert_eq!(mode(&copies("kiro")[0]), 0o600);
    for i in 0..9 {
        d.set("kiro", i % 2 == 1);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(copies("kiro").len(), 5);
    assert!(!fs::read_dir(d.dir.join(".kiro/settings")).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".part")));
}
