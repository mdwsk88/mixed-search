//! A page a search found, and how the text of a reply is made plain.

use serde::Serialize;
use serde_json::Value;
use std::hash::{DefaultHasher, Hash, Hasher};
use url::Url;

/// The most of a page's text passed on.
pub const PAGE_TEXT: usize = 1500;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Page {
    pub title: String,
    pub url: String,
    pub text: String,
    pub age: String,
}

impl Page {
    /// None for a hit nobody can open: no http(s) address, or one with a login in it.
    pub fn new(title: &str, url: &str, text: &str, age: &str) -> Option<Page> {
        let url = url.trim();
        let parsed = Url::parse(url).ok()?;
        if !matches!(parsed.scheme(), "http" | "https") || !parsed.username().is_empty() || parsed.password().is_some() {
            return None;
        }
        let title = plain(title);
        Some(Page { title: if title.is_empty() { url.into() } else { title }, url: url.into(), text: clip(&plain(text), PAGE_TEXT), age: when(age).into() })
    }
}

/// Text without the tags some engines mark matches with, its common HTML
/// entities decoded, on one line.
pub fn plain(s: &str) -> String {
    let mut bare = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        let Some(j) = rest[i..].find('>') else { break };
        bare.push_str(&rest[..i]);
        rest = &rest[i + j + 1..];
    }
    bare.push_str(rest);
    decode(&bare).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        // the longest entity read here is a number of ten digits
        let end = rest.char_indices().take(14).find(|&(_, c)| c == ';').map(|(j, _)| j);
        match end.and_then(|j| entity(&rest[1..j]).map(|c| (j, c))) {
            Some((j, c)) => {
                out.push(c);
                rest = &rest[j + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(e: &str) -> Option<char> {
    if let Some(n) = e.strip_prefix('#') {
        let code = match n.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => n.parse().ok()?,
        };
        return char::from_u32(code).filter(|&c| c != '\0');
    }
    Some(match e.to_ascii_lowercase().as_str() {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        _ => return None,
    })
}

pub fn clip(s: &str, n: usize) -> String {
    match s.char_indices().nth(n) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.into(),
    }
}

pub fn first_chars(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |(i, _)| &s[..i])
}

/// A query cut to the 50 words and 400 characters Brave and You.com's free
/// search take; a longer one is refused. It ends on a whole word where one is near.
pub fn short_query(s: &str) -> String {
    const WORDS: usize = 50;
    const CHARS: usize = 400;
    let words: Vec<&str> = s.split_whitespace().collect();
    if words.len() <= WORDS && s.chars().count() <= CHARS {
        return s.into();
    }
    let out = words[..words.len().min(WORDS)].join(" ");
    if out.chars().count() <= CHARS {
        return out;
    }
    let cut = first_chars(&out, CHARS);
    match cut.rfind(' ') {
        Some(i) if cut[i..].chars().count() <= 40 => cut[..i].into(),
        _ => cut.into(),
    }
}

/// `o[name]`, else the key that differs only in case.
pub fn field<'a>(o: &'a Value, name: &str) -> &'a Value {
    let Some(map) = o.as_object() else { return &Value::Null };
    map.get(name).or_else(|| map.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v)).unwrap_or(&Value::Null)
}

pub fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

/// The first of `names` that holds something.
pub fn first_of(o: &Value, names: &[&str]) -> String {
    names.iter().map(|n| text(field(o, n))).find(|s| !s.is_empty()).unwrap_or_default()
}

/// What only says where a link was clicked, not which page it opens. A name
/// such as "ref" may choose the page, so it is not here.
fn tracking(name: &str) -> bool {
    const NAMES: [&str; 25] = [
        "gclid", "gclsrc", "dclid", "gbraid", "wbraid", "gad_source", "gad_campaignid", "srsltid", "_ga", "_gl", "fbclid", "igshid", "msclkid", "twclid", "ttclid", "li_fat_id",
        "yclid", "mc_cid", "mc_eid", "_hsenc", "_hsmi", "spm", "scm", "from_wecom", "wxshare_count",
    ];
    let n = name.to_ascii_lowercase();
    n.strip_prefix("utm_").is_some_and(|r| !r.is_empty()) || NAMES.contains(&n.as_str())
}

/// What a text says, to hold against another's: its letters and digits, without
/// the addresses in it, in overlapping runs of eight.
pub struct Says(Vec<u64>);

impl Says {
    pub fn of(text: &str) -> Says {
        let mut plain: Vec<char> = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find("http") {
            plain.extend(letters(&rest[..at]));
            let from = &rest[at..];
            let address = from.starts_with("http://") || from.starts_with("https://");
            let end = if address { from.find(|c: char| c.is_whitespace() || ")]>\"".contains(c)).unwrap_or(from.len()) } else { 4 };
            plain.extend(letters(if address { "" } else { &from[..end] }));
            rest = &from[end..];
        }
        plain.extend(letters(rest));
        let mut runs: Vec<u64> = plain
            .windows(8)
            .map(|run| {
                let mut h = DefaultHasher::new();
                run.hash(&mut h);
                h.finish()
            })
            .collect();
        runs.sort_unstable();
        runs.dedup();
        Says(runs)
    }

    /// Four fifths of the shorter one is in the other. In 80 questions this found something
    /// said twice in 33 and lost no point; at seven tenths a manual's pages for two versions
    /// became one. A short text proves nothing.
    pub fn same(&self, other: &Says) -> bool {
        let (short, long) = if self.0.len() < other.0.len() { (&self.0, &other.0) } else { (&other.0, &self.0) };
        if short.len() < 100 {
            return false;
        }
        let mut long = long.iter().peekable();
        let both = short.iter().filter(|run| {
            while long.next_if(|x| x < run).is_some() {}
            long.peek() == Some(run)
        });
        both.count() * 5 >= short.len() * 4
    }
}

fn letters(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric())
}

/// "2026-06-30T00:00:00Z" says no more than its day.
pub fn when(age: &str) -> &str {
    match age.split_once('T') {
        Some((day, time)) if day.len() == 10 && time.starts_with("00:00:00") => day,
        _ => age,
    }
}

/// A page's address as two engines may write it apart: http and https alike,
/// no www., #fragment or closing slash; its ?query kept but for tracking.
pub fn page_key(raw: &str) -> String {
    let Ok(u) = Url::parse(raw.trim()) else { return raw.trim().into() };
    let host = u.host_str().unwrap_or_default().to_ascii_lowercase();
    let port = u.port().map(|p| format!(":{p}")).unwrap_or_default();
    let query: Vec<&str> = u.query().unwrap_or_default().split('&').filter(|p| !p.is_empty() && !tracking(p.split('=').next().unwrap_or_default())).collect();
    let query = if query.is_empty() { String::new() } else { format!("?{}", query.join("&")) };
    format!("https://{}{port}{}{query}", host.strip_prefix("www.").unwrap_or(&host), u.path().trim_end_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_made_plain() {
        assert_eq!(plain("  <b>双向</b>\n绑定 &amp; &lt;x&gt; &#20013;&#x6587;&nbsp;&bogus; a & b"), "双向 绑定 & <x> 中文 &bogus; a & b");
        assert_eq!(plain("1 < 2"), "1 < 2");
        assert_eq!(plain("&#0;&#x110000;"), "&#0;&#x110000;");
        assert_eq!(clip("一二三", 2), "一二…");
    }

    #[test]
    fn a_page_needs_an_address_that_opens() {
        for bad in ["", "not a url", "ftp://example.com/", "https://u:p@example.com/", "javascript:alert(1)"] {
            assert_eq!(Page::new("t", bad, "", ""), None, "{bad}");
        }
        assert_eq!(Page::new(" ", " https://example.com/a ", "x", "").unwrap().title, "https://example.com/a");
    }

    #[test]
    fn the_same_text_is_known_under_another_address() {
        let words = |from: usize, to: usize| (from..to).map(|i| format!("word{} 内容{i} ", i * 7919 % 1000)).collect::<String>();
        let says = |s: &str| Says::of(s);
        let page = words(0, 60);
        let linked = page.replace("word0 ", "[word0](https://example.com/a/very/long/address?x=1) ");
        assert!(says(&page).same(&says(&linked)) && says(&linked).same(&says(&page)));
        assert!(says(&words(0, 30)).same(&says(&page)), "a part of it");
        assert!(says(&words(6, 66)).same(&says(&page)), "nine tenths of it");
        assert!(!says(&words(20, 80)).same(&says(&page)), "two thirds of it: another version");
        assert!(!says(&words(100, 160)).same(&says(&page)));
        assert!(!says("正文").same(&says("正文")) && !says("").same(&says("")), "too short to tell");
        assert_eq!(says("see http and https://a.b/c now").0.len(), says("seehttpandnow").0.len());
    }

    #[test]
    fn a_day_is_said_as_a_day() {
        for (age, said) in [("2024-06-30T00:00:00Z", "2024-06-30"), ("2024-06-30T00:00:00.000+08:00", "2024-06-30"), ("2024-06-30T08:15:00Z", "2024-06-30T08:15:00Z"), ("2 days ago", "2 days ago"), ("", "")] {
            assert_eq!(when(age), said);
        }
    }

    #[test]
    fn one_page_written_two_ways_is_one() {
        let same = ["https://example.com/a?id=1", "http://www.Example.com/a/?utm_source=x&id=1#top", "https://example.com/a?id=1&gclid=9&spm=a2c4g"];
        assert!(same.iter().all(|u| page_key(u) == same[0]), "{:?}", same.map(page_key));
        for other in ["https://example.com/a?id=2", "https://example.com/a?id=1&ref=2", "https://example.com:8443/a?id=1", "https://example.com/A?id=1"] {
            assert_ne!(page_key(other), page_key(same[0]));
        }
    }

    #[test]
    fn long_queries_are_cut_between_words() {
        assert_eq!(short_query("a  b"), "a  b");
        assert_eq!(short_query(&"词 ".repeat(60)).split(' ').count(), 50);
        let long = short_query(&"abcdefghi ".repeat(49).replace("abcdefghi", "abcdefghijk"));
        assert!(long.chars().count() <= 400 && long.ends_with("abcdefghijk"));
    }
}
