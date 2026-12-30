//! What the user chose, and the keys, in a folder of our own that only the
//! user can read. Both programs read it anew for every search, so a change in
//! the app holds for sessions already open.

use crate::{
    http::near,
    mix::Plan,
    sources::{Ask, SOURCES, Source, source},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
};
use url::Url;

/// What the search program is called in a client's settings.
pub const NAME: &str = "mixed-search";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Strategy {
    /// The best source for Chinese and the best for English: as much for a
    /// model to read as from one source alone.
    #[default]
    Both,
    /// More results, and one source more where the user has a key.
    More,
    /// The user's own choice.
    Own,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub strategy: Strategy,
    /// The sources of the user's own mix, in order.
    pub own: Vec<String>,
    /// How many results an AI is given; None for the usual number.
    pub give: Option<usize>,
    /// A source's own address, by its id.
    pub addresses: BTreeMap<String, String>,
    /// The clients whose built-in search we turned off, and what the setting was.
    pub quieted: BTreeMap<String, Option<String>>,
    /// What a newer version wrote, kept as it is.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

pub type Keys = BTreeMap<String, String>;

/// Where everything of ours is kept.
#[derive(Clone, Debug)]
pub struct Store(PathBuf);

impl Default for Store {
    fn default() -> Self {
        let var = |name: &str| env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = || env::home_dir().unwrap_or_default();
        Store(var("MIXED_SEARCH_HOME").unwrap_or_else(|| {
            if cfg!(target_os = "macos") {
                home().join("Library/Application Support/MixedSearch")
            } else if cfg!(windows) {
                var("APPDATA").unwrap_or_else(|| home().join("AppData/Roaming")).join("MixedSearch")
            } else {
                var("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config")).join(NAME)
            }
        }))
    }
}

impl Store {
    pub fn at(dir: impl Into<PathBuf>) -> Store {
        Store(dir.into())
    }
    pub fn dir(&self) -> &Path {
        &self.0
    }
    /// The search program a client starts: a copy of our own, so it stays
    /// where it is when the app is moved or updated.
    pub fn program(&self) -> PathBuf {
        self.0.join("bin").join(if cfg!(windows) { "mixed-search-mcp.exe" } else { "mixed-search-mcp" })
    }

    pub fn settings(&self) -> Settings {
        self.read("settings.json")
    }
    pub fn keys(&self) -> Keys {
        self.read("keys.json")
    }
    pub fn save_settings(&self, s: &Settings) -> io::Result<()> {
        self.write("settings.json", s)
    }
    pub fn save_keys(&self, k: &Keys) -> io::Result<()> {
        self.write("keys.json", k)
    }

    fn read<T: Default + serde::de::DeserializeOwned>(&self, name: &str) -> T {
        fs::read(self.0.join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    fn write(&self, name: &str, value: &impl Serialize) -> io::Result<()> {
        make_private_dir(&self.0)?;
        let path = self.0.join(name);
        // one that was broken by hand is put aside, not written over: it may hold keys
        if fs::read(&path).is_ok_and(|old| serde_json::from_slice::<Map<String, Value>>(&old).is_err()) {
            fs::rename(&path, path.with_extension("broken.json"))?;
        }
        write_whole(&path, &serde_json::to_vec_pretty(value)?, true)
    }

    /// Puts `from` in as the search program unless it is the same already.
    pub fn install_program(&self, from: &Path) -> io::Result<()> {
        let to = self.program();
        let new = fs::read(from)?;
        if fs::read(&to).is_ok_and(|old| old == new) {
            return Ok(());
        }
        make_private_dir(&self.0)?;
        make_private_dir(to.parent().unwrap_or(&self.0))?;
        // moved into place, never written over: sessions may be running the old one
        let part = to.with_extension("new");
        fs::write(&part, new)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&part, fs::Permissions::from_mode(0o755))?;
        }
        #[cfg(windows)]
        {
            let old = to.with_extension("old");
            let _ = fs::remove_file(&old);
            let _ = fs::rename(&to, &old);
        }
        fs::rename(&part, &to)
    }
}

fn make_private_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Writes a file in one step, so nobody reads half of it. It keeps the mode the
/// file had; a private or new one is the user's alone.
pub fn write_whole(path: &Path, bytes: &[u8], private: bool) -> io::Result<()> {
    // through a link, so a settings file kept elsewhere stays linked
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.into());
    let mut part = path.clone().into_os_string();
    part.push(format!(".{}.part", std::process::id()));
    let part = PathBuf::from(part);
    let write = || -> io::Result<()> {
        use io::Write;
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut f = options.open(&part)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        if !private && let Ok(old) = fs::metadata(&path) {
            fs::set_permissions(&part, old.permissions())?;
        }
        fs::rename(&part, &path)
    };
    write().inspect_err(|_| {
        let _ = fs::remove_file(&part);
    })
}

/// The sources that can be asked now: with a key, or needing none.
fn ready<'a>(settings: &'a Settings, keys: &'a Keys) -> impl Iterator<Item = Ask> + 'a {
    SOURCES.iter().filter_map(|s| ask(s, settings, keys))
}

/// How a source is asked, None when what it needs isn't there.
pub fn ask(s: &'static Source, settings: &Settings, keys: &Keys) -> Option<Ask> {
    let key = keys.get(s.id).map(|k| k.trim().to_string()).unwrap_or_default();
    let address = settings.addresses.get(s.id).map(|a| a.trim().to_string()).unwrap_or_default();
    ((s.free || !key.is_empty()) && (!s.needs_address || !address.is_empty())).then_some(Ask { source: s, key, address })
}

/// An own address as it is kept; None for one that can't be asked. "192.168.1.5:8080" will do.
pub fn address(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Some(String::new());
    }
    let whole = if typed.contains("://") { typed.to_string() } else { format!("{}://{typed}", if near(&format!("http://{typed}")) { "http" } else { "https" }) };
    let ok = !whole.chars().any(char::is_whitespace) && Url::parse(&whole).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some());
    ok.then(|| whole.trim_end_matches('/').to_string())
}

impl Strategy {
    /// How many results are passed on when the user doesn't say. In 80 questions the best
    /// two were at 98 % with six and at 99 % with all twelve; the seven other mixes tried
    /// needed ten to come within a point of all they found.
    pub fn usual(self) -> usize {
        if self == Strategy::Both { 6 } else { 10 }
    }
}

/// Who a search asks. The user's own mix is kept to; the others have up to
/// three more standing by for one that fails.
pub fn plan(settings: &Settings, keys: &Keys) -> Plan {
    let keep = settings.give.unwrap_or(settings.strategy.usual());
    if settings.strategy == Strategy::Own {
        let ask: Vec<Ask> = settings.own.iter().filter_map(|id| ask(source(id)?, settings, keys)).collect();
        if ask.len() >= 2 {
            let width = ask.len();
            return Plan { ask, width, keep };
        }
    }
    let mut ask: Vec<Ask> = ready(settings, keys).collect();
    // the measured best, then what the user got a key for, then what is free to all
    ask.sort_by_key(|a| if a.source.best.is_some() { 0 } else { 1 + a.key.is_empty() as u8 });
    let more = settings.strategy == Strategy::More;
    let width = if more && ask.get(2).is_some_and(|a| !a.key.is_empty()) { 3 } else { 2 };
    ask.truncate(width + 3);
    Plan { ask, width, keep }
}
