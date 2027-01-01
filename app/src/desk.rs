//! What the window shows and may ask for. What it is told says whether there
//! is a key, never the key.

use mixed_search_core::{
    clients::{self, Client, Homes},
    config::{self, Keys, Settings, Store, Strategy, plan},
    http::Http,
    mix::{self, MOST, Rests},
    sources::{SOURCES, source, together},
    why::Why,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{Mutex, MutexGuard},
};

pub struct Desk {
    store: Store,
    homes: Homes,
    /// The search program that came with the app.
    program: PathBuf,
    http: Http,
    rests: Rests,
    /// The clients the user connected since the app was opened. Held while files are changed: one change at a time.
    wanted: Mutex<BTreeSet<String>>,
}

type Done = Result<(), String>;

impl Desk {
    pub fn new(store: Store, homes: Homes, program: PathBuf) -> Desk {
        Desk { store, homes, program, http: Http::default(), rests: Rests::default(), wanted: Mutex::default() }
    }

    fn turn(&self) -> MutexGuard<'_, BTreeSet<String>> {
        self.wanted.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn clients(&self) -> Vec<Client> {
        clients::found(&self.homes, &self.store)
    }

    pub fn state(&self) -> Value {
        let (settings, keys) = (self.store.settings(), self.store.keys());
        let engines = SOURCES.iter().map(|s| {
            let mut e = json!(s);
            e["hasKey"] = json!(keys.get(s.id).is_some_and(|k| !k.is_empty()));
            e["address"] = json!(settings.addresses.get(s.id));
            e["ready"] = json!(config::ask(s, &settings, &keys).is_some());
            e
        });
        let mix = plan(&settings, &keys);
        let asked: Vec<&str> = mix.ask[..mix.width].iter().map(|a| a.source.id).collect();
        json!({
            "strategy": settings.strategy,
            "together": together(&asked, mix.keep),
            "asked": asked,
            "give": settings.give,
            "usual": settings.strategy.usual(),
            "engines": engines.collect::<Vec<_>>(),
            "clients": self.clients(),
        })
    }

    fn set(&self, change: impl FnOnce(&mut Settings, &mut Keys) -> Done) -> Done {
        let _turn = self.turn();
        let (mut settings, mut keys) = (self.store.settings(), self.store.keys());
        let before = (settings.clone(), keys.clone());
        change(&mut settings, &mut keys)?;
        let saved = if keys == before.1 { Ok(()) } else { self.store.save_keys(&keys) };
        saved.and_then(|()| if settings == before.0 { Ok(()) } else { self.store.save_settings(&settings) }).map_err(|e| format!("没能保存：{}", e.kind()))
    }

    pub fn strategy(&self, to: Strategy) -> Done {
        self.set(|s, keys| {
            // the user's own mix starts as the one in use
            if to == Strategy::Own && s.strategy != Strategy::Own && asked(&Settings { strategy: to, ..s.clone() }, keys) != s.own {
                s.own = asked(s, keys);
            }
            s.strategy = to;
            Ok(())
        })
    }

    /// How many results an AI is given; None for the usual number.
    pub fn give(&self, n: Option<usize>) -> Done {
        if n.is_some_and(|n| !(1..=MOST).contains(&n)) {
            return Err(format!("条数要在 1 到 {MOST} 之间"));
        }
        self.set(|s, _| {
            s.give = n;
            Ok(())
        })
    }

    pub fn own(&self, ids: Vec<String>) -> Done {
        self.set(|s, keys| {
            let mut own: Vec<String> = Vec::new();
            for id in ids {
                let known = source(&id).ok_or("没有这个搜索源")?;
                config::ask(known, s, keys).ok_or_else(|| format!("{} 还没填{}", known.name, if known.needs_address { "地址" } else { "密钥" }))?;
                if !own.contains(&id) {
                    own.push(id);
                }
            }
            if own.len() < 2 {
                return Err("至少要两家不同的搜索源".into());
            }
            (s.own, s.strategy) = (own, Strategy::Own);
            Ok(())
        })
    }

    /// An empty key takes it away.
    pub fn key(&self, id: &str, key: &str) -> Done {
        source(id).ok_or("没有这个搜索源")?;
        let key = key.trim();
        if key.chars().any(|c| c.is_whitespace() || c.is_control() || !c.is_ascii()) {
            return Err("密钥里不该有空格、换行或中文，看看是不是多复制了".into());
        }
        self.set(|_, keys| {
            if key.is_empty() { keys.remove(id) } else { keys.insert(id.into(), key.into()) };
            Ok(())
        })
    }

    pub fn address(&self, id: &str, address: &str) -> Done {
        source(id).ok_or("没有这个搜索源")?;
        let address = config::address(address).ok_or("地址要像 http://192.168.1.5:8080 这样")?;
        self.set(|s, _| {
            if address.is_empty() { s.addresses.remove(id) } else { s.addresses.insert(id.into(), address) };
            Ok(())
        })
    }

    pub async fn test(&self, id: &str) -> Value {
        let Some(known) = source(id) else { return Value::Null };
        let Some(ask) = config::ask(known, &self.store.settings(), &self.store.keys()) else {
            return json!({"why": if known.needs_address { Why::NeedsAddress } else { Why::NeedsKey }.zh()});
        };
        let got = mix::test(&self.http, &ask).await;
        json!({"ms": got.ms, "found": got.found, "why": got.why.map(|w| w.zh())})
    }

    pub async fn search(&self, query: &str) -> Value {
        let plan = plan(&self.store.settings(), &self.store.keys());
        let got = mix::search(&self.http, &self.rests, &plan, query, None).await;
        let asked: Vec<Value> = got.asked.iter().map(|a| json!({"id": a.id, "ms": a.ms, "found": a.found, "why": a.why.as_ref().map(Why::zh)})).collect();
        json!({"hits": got.hits, "unique": got.unique, "kept": got.kept, "asked": asked})
    }

    pub fn connect(&self, id: &str, on: bool) -> Done {
        let mut wanted = self.turn();
        if on { wanted.insert(id.into()) } else { wanted.remove(id) };
        self.put(id, on)
    }
    fn put(&self, id: &str, on: bool) -> Done {
        if on {
            self.store.install_program(&self.program).map_err(|e| format!("没能放好搜索程序：{}", e.kind()))?;
        }
        clients::connect(id, on, &self.homes, &self.store).map_err(|e| e.to_string())?;
        // its own search gives way to ours, and comes back when ours goes
        let mut settings = self.store.settings();
        if on || settings.quieted.contains_key(id) {
            self.quiet(id, on, &mut settings).map_err(|e| if on { format!("接入了，但没能关掉它自带的搜索。{e}") } else { format!("断开了，但没能恢复它自带的搜索。{e}") })?;
        }
        Ok(())
    }

    /// Every client there is; the ones whose settings can't be read are left out.
    pub fn connect_all(&self, on: bool) -> Done {
        let failed: Vec<String> = self.clients().iter().filter(|c| c.connected != on && !c.broken).filter_map(|c| Some(format!("{}：{}", c.name, self.connect(c.id, on).err()?))).collect();
        if failed.is_empty() { Ok(()) } else { Err(failed.join("；")) }
    }

    /// Puts back what a client wrote over: one that is running may save its
    /// settings as it had them in mind before ours were in. True when it had to.
    pub fn keep(&self) -> bool {
        let wanted = self.turn();
        let lost: Vec<Client> = self.clients().into_iter().filter(|c| !c.connected && !c.broken && wanted.contains(c.id)).collect();
        lost.iter().for_each(|c| drop(self.put(c.id, true)));
        !lost.is_empty()
    }

    pub fn hush(&self, id: &str, off: bool) -> Done {
        let _turn = self.turn();
        self.quiet(id, off, &mut self.store.settings())
    }
    fn quiet(&self, id: &str, off: bool, settings: &mut Settings) -> Done {
        clients::hush(id, off, &self.homes, &self.store, settings).map_err(|e| e.to_string())?;
        self.store.save_settings(settings).map_err(|e| format!("没能保存：{}", e.kind()))
    }

    /// Clients start a copy of the search program: a newer app brings a newer one.
    pub fn update_program(&self) {
        if self.store.program().exists() {
            let _ = self.store.install_program(&self.program);
        }
    }
}

fn asked(settings: &Settings, keys: &Keys) -> Vec<String> {
    let plan = plan(settings, keys);
    plan.ask[..plan.width].iter().map(|a| a.source.id.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs, path::Path};

    fn desk(name: &str) -> (Desk, PathBuf) {
        let dir = env::temp_dir().join(format!("mixed-search-desk-{name}-{}", std::process::id()));
        fs::create_dir_all(dir.join(".codex")).unwrap();
        fs::write(dir.join(".claude.json"), r#"{"numStartups":1}"#).unwrap();
        fs::write(dir.join("program"), "one").unwrap();
        (Desk::new(Store::at(dir.join("ours")), Homes::under(&dir), dir.join("program")), dir)
    }
    fn text(p: &Path) -> String {
        fs::read_to_string(p).unwrap()
    }

    #[test]
    fn it_works_untouched_and_says_no_key() {
        let (d, dir) = desk("state");
        let s = d.state();
        assert_eq!((&s["strategy"], &s["asked"], &s["together"]), (&json!("both"), &json!(["keenable", "parallel"]), &Value::Null));
        assert_eq!(s["clients"].as_array().unwrap().len(), 2);
        assert!(!dir.join("ours").exists(), "looking wrote something");
        assert_eq!((&s["give"], &s["usual"]), (&Value::Null, &json!(6)));
        d.give(Some(20)).unwrap();
        assert!(d.give(Some(0)).is_err() && d.give(Some(31)).is_err());
        assert_eq!(d.state()["give"], 20);
        d.give(None).unwrap();
        d.key("tavily", " made-up\n").unwrap();
        let s = d.state();
        assert!(!s.to_string().contains("made-up") && s["engines"].as_array().unwrap().iter().any(|e| e["id"] == "tavily" && e["hasKey"] == true && e["ready"] == true));
        for bad in ["a b", "密钥", "a\nb"] {
            assert!(d.key("exa", bad).is_err());
        }
        d.key("tavily", "").unwrap();
        assert_eq!(text(&dir.join("ours/keys.json")).trim(), "{}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_own_mix_starts_as_the_one_in_use_and_keeps_to_two() {
        let (d, dir) = desk("own");
        d.strategy(Strategy::Own).unwrap();
        assert_eq!(d.state()["asked"], json!(["keenable", "parallel"]));
        assert_eq!(d.own(vec!["deepseek".into(), "parallel".into()]), Err("DeepSeek 还没填密钥".into()));
        d.key("deepseek", "k").unwrap();
        d.own(vec!["deepseek".into(), "parallel".into()]).unwrap();
        assert!(d.own(vec!["parallel".into(), "parallel".into()]).is_err());
        assert_eq!(d.state()["asked"], json!(["deepseek", "parallel"]));
        // it is kept while another strategy is in use
        d.strategy(Strategy::Both).unwrap();
        d.strategy(Strategy::Own).unwrap();
        assert_eq!(d.state()["asked"], json!(["deepseek", "parallel"]));
        d.address("searxng", "192.168.1.5:8080/").unwrap();
        assert_eq!(d.state()["together"], 94);
        d.own(vec!["searxng".into(), "parallel".into()]).unwrap();
        assert_eq!(d.state()["together"], Value::Null);
        assert!(d.address("searxng", "not an address").is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_client_is_connected_and_let_go_whole() {
        let (d, dir) = desk("connect");
        d.connect_all(true).unwrap();
        let clients = d.state()["clients"].clone();
        assert!(clients.as_array().unwrap().iter().all(|c| c["connected"] == true && c["quiet"] == true), "{clients}");
        assert_eq!(text(&dir.join("ours/bin/mixed-search-mcp")), "one");
        // a client that is running writes back what it had in mind
        fs::write(dir.join(".claude.json"), r#"{"numStartups":2}"#).unwrap();
        assert!(d.keep() && !d.keep());
        assert_eq!(serde_json::from_str::<Value>(&text(&dir.join(".claude.json"))).unwrap()["numStartups"], 2);
        let connected = || d.clients().iter().filter(|c| c.connected).map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(connected(), ["claude-code", "codex"]);
        // but never one the user has let go meanwhile
        d.connect("codex", false).unwrap();
        assert!(!d.keep());
        assert_eq!(connected(), ["claude-code"]);
        d.connect("codex", true).unwrap();
        // a newer app brings its newer program along
        fs::write(dir.join("program"), "two").unwrap();
        d.update_program();
        assert_eq!(text(&dir.join("ours/bin/mixed-search-mcp")), "two");
        d.hush("codex", false).unwrap();
        assert!(connected().contains(&"codex") && !text(&dir.join(".codex/config.toml")).contains("web_search"));
        d.connect_all(false).unwrap();
        assert!(connected().is_empty());
        assert!(!text(&dir.join(".claude/settings.json")).contains("WebSearch"));
        assert_eq!(text(&dir.join(".codex/config.toml")).trim(), "");
        fs::remove_dir_all(dir).unwrap();
    }
}
