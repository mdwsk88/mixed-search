//! What is chosen, kept, and asked because of it.

use mixed_search_core::config::{Keys, Settings, Store, Strategy, address, plan};
use std::{env, fs};

fn keys(ids: &[&str]) -> Keys {
    ids.iter().map(|i| (i.to_string(), "k".to_string())).collect()
}
fn asked(strategy: Strategy, own: &[&str], with: &[&str]) -> (Vec<&'static str>, usize) {
    let s = Settings { strategy, own: own.iter().map(|x| x.to_string()).collect(), ..Default::default() };
    let p = plan(&s, &keys(with));
    (p.ask[..p.width].iter().map(|a| a.source.id).collect(), p.ask.len() - p.width)
}

#[test]
fn a_strategy_never_asks_fewer_than_two() {
    for strategy in [Strategy::Both, Strategy::More, Strategy::Own] {
        for with in [&[][..], &["deepseek"], &["tavily"], &["deepseek", "tavily", "exa"]] {
            for own in [&[][..], &["deepseek"], &["kagi", "brave"], &["parallel", "keenable"]] {
                let (now, _) = asked(strategy, own, with);
                assert!(now.len() >= 2, "{strategy:?} {own:?} {with:?}: {now:?}");
            }
        }
    }
}

#[test]
fn with_no_key_at_all_it_works() {
    assert_eq!(asked(Strategy::Both, &[], &[]), (vec!["keenable", "parallel"], 3));
    assert_eq!(asked(Strategy::More, &[], &[]).0, ["keenable", "parallel"]);
    let keep = |strategy, give| plan(&Settings { strategy, give, ..Default::default() }, &keys(&["deepseek"])).keep;
    assert_eq!((keep(Strategy::Both, None), keep(Strategy::More, None), keep(Strategy::Own, None)), (6, 10, 10));
    assert_eq!((keep(Strategy::Both, Some(20)), keep(Strategy::More, Some(6))), (20, 6));
}

#[test]
fn a_key_brings_one_more_in_and_stands_by_first() {
    assert_eq!(asked(Strategy::More, &[], &["tavily"]).0, ["keenable", "parallel", "tavily"]);
    let p = plan(&Settings::default(), &keys(&["tavily", "parallel"]));
    assert_eq!(p.ask.iter().map(|a| (a.source.id, a.key.is_empty())).collect::<Vec<_>>()[..3], [("keenable", true), ("parallel", false), ("tavily", false)]);
}

#[test]
fn the_users_own_mix_is_kept_to() {
    assert_eq!(asked(Strategy::Own, &["exa", "deepseek", "parallel"], &["exa", "deepseek"]), (vec!["exa", "deepseek", "parallel"], 0));
}

#[test]
fn settings_and_keys_are_the_users_alone_and_newer_ones_survive() {
    let dir = env::temp_dir().join(format!("mixed-search-store-{}", std::process::id()));
    let store = Store::at(&dir);
    assert_eq!(store.settings(), Settings::default());
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("settings.json"), r#"{"strategy":"own","own":["exa","tavily"],"fromLater":{"x":1}}"#).unwrap();
    let mut s = store.settings();
    s.strategy = Strategy::More;
    store.save_settings(&s).unwrap();
    store.save_keys(&keys(&["exa"])).unwrap();
    assert!(fs::read_to_string(dir.join("settings.json")).unwrap().contains("fromLater"));
    assert_eq!(store.settings().own, ["exa", "tavily"]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &str| fs::metadata(dir.join(p)).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode("keys.json"), mode("settings.json"), mode("")), (0o600, 0o600, 0o700));
    }
    fs::write(dir.join("keys.json"), "{\"exa\": \"mine\" oops").unwrap();
    store.save_keys(&keys(&["tavily"])).unwrap();
    assert!(fs::read_to_string(dir.join("keys.broken.json")).unwrap().contains("mine") && store.keys().contains_key("tavily"));
    let program = dir.join("new-one");
    fs::write(&program, "one").unwrap();
    store.install_program(&program).unwrap();
    fs::write(&program, "two").unwrap();
    store.install_program(&program).unwrap();
    assert_eq!(fs::read_to_string(store.program()).unwrap(), "two");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_address_as_people_type_it() {
    for (typed, kept) in [("192.168.1.5:8080/", "http://192.168.1.5:8080"), (" localhost:8888 ", "http://localhost:8888"), ("searx.example.com", "https://searx.example.com"), ("https://a.com/searx/", "https://a.com/searx"), ("", "")] {
        assert_eq!(address(typed).as_deref(), Some(kept), "{typed}");
    }
    for bad in ["not an address", "ftp://a.com", "file:///etc", "https://"] {
        assert_eq!(address(bad), None, "{bad}");
    }
}
