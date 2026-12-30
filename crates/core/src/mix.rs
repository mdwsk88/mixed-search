//! Asking several sources at once and merging what they found.

use crate::{
    http::Http,
    page::{Page, Says, page_key},
    sources::{Ask, Fail},
    why::Why,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    task::JoinSet,
    time::{Instant, timeout, timeout_at},
};

/// Results each source is asked for, unless more are wanted.
pub const EACH: usize = 6;
/// The most that are passed on.
pub const MOST: usize = 30;

/// One source is waited for this long…
const SOURCE: Duration = Duration::from_secs(8);
/// …and, once another has found something, only this much longer: an agent is waiting.
const GRACE: Duration = Duration::from_secs(4);

/// Who is asked: the first `width` at once, the rest in the place of one that
/// fails or finds nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub ask: Vec<Ask>,
    pub width: usize,
    /// How many of the merged results are passed on.
    pub keep: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Hit {
    #[serde(flatten)]
    pub page: Page,
    /// The sources that found it, by id, and its place in the list of each.
    pub by: Vec<(&'static str, usize)>,
}

/// How one source did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Asked {
    pub id: &'static str,
    pub ms: u64,
    pub found: usize,
    pub why: Option<Why>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Mixed {
    /// All that was found, merged: first the `unique` ones, then those that say the same
    /// as one of them under another address.
    pub hits: Vec<Hit>,
    pub unique: usize,
    /// The first of them, which are passed on.
    pub kept: usize,
    pub asked: Vec<Asked>,
}

/// Sources left alone for a while after a refusal, so a used-up key isn't asked at every search.
#[derive(Clone, Default)]
pub struct Rests(Arc<Mutex<HashMap<String, Instant>>>);

impl Rests {
    fn key(ask: &Ask) -> String {
        [ask.source.id, &ask.address, &ask.key].join("\n")
    }
    fn left(&self, ask: &Ask) -> Option<Duration> {
        let rests = self.0.lock().unwrap_or_else(|e| e.into_inner());
        rests.get(&Self::key(ask))?.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())
    }
    fn set(&self, ask: &Ask, seconds: Option<u64>) {
        let mut rests = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match seconds {
            Some(s) => rests.insert(Self::key(ask), Instant::now() + Duration::from_secs(s)),
            None => rests.remove(&Self::key(ask)),
        };
    }
}

async fn ask_one(http: &Http, rests: &Rests, ask: &Ask, query: &str, n: usize) -> Result<Vec<Page>, Why> {
    if let Some(left) = rests.left(ask) {
        return Err(Why::Resting { minutes: left.as_secs().div_ceil(60) });
    }
    match timeout(SOURCE, ask.search(http, query, n)).await {
        Ok(Ok(pages)) => {
            rests.set(ask, None);
            Ok(pages)
        }
        Ok(Err(Fail { why, rest })) => {
            if rest.is_some() {
                rests.set(ask, rest);
            }
            Err(why)
        }
        Err(_) => Err(Why::Slow),
    }
}

/// `count` is how many results are wanted in all, when the caller says so.
pub async fn search(http: &Http, rests: &Rests, plan: &Plan, query: &str, count: Option<usize>) -> Mixed {
    let want = count.unwrap_or(plan.keep).clamp(1, MOST);
    // a fifth more than wanted: some are found twice
    let n = (want + want / 5).div_ceil(plan.width.max(1)).clamp(EACH, 20);
    let mut found: Vec<Option<Vec<Page>>> = vec![None; plan.ask.len()];
    let mut asked: Vec<(usize, Asked)> = Vec::new();
    let mut waiting: HashMap<usize, Instant> = HashMap::new();
    let mut tasks = JoinSet::new();
    let mut next = 0;
    let mut start = |tasks: &mut JoinSet<_>, waiting: &mut HashMap<usize, Instant>| {
        let Some(ask) = plan.ask.get(next).cloned() else { return };
        let (http, rests, query, i) = (http.clone(), rests.clone(), query.to_string(), next);
        waiting.insert(i, Instant::now());
        tasks.spawn(async move { (i, ask_one(&http, &rests, &ask, &query, n).await) });
        next += 1;
    };
    for _ in 0..plan.width.max(1) {
        start(&mut tasks, &mut waiting);
    }
    // no source is waited for past its own limit, so this is never reached before one has found something
    let mut until = Instant::now() + SOURCE * (plan.ask.len() as u32 + 1);
    while let Ok(Some(Ok((i, got)))) = timeout_at(until, tasks.join_next()).await {
        let ms = waiting.remove(&i).map_or(0, |t| t.elapsed().as_millis() as u64);
        let id = plan.ask[i].source.id;
        match got {
            Ok(pages) if !pages.is_empty() => {
                asked.push((i, Asked { id, ms, found: pages.len(), why: None }));
                found[i] = Some(pages);
                until = until.min(Instant::now() + GRACE);
            }
            other => {
                asked.push((i, Asked { id, ms, found: 0, why: other.err() }));
                start(&mut tasks, &mut waiting);
            }
        }
    }
    asked.extend(waiting.into_iter().map(|(i, t)| (i, Asked { id: plan.ask[i].source.id, ms: t.elapsed().as_millis() as u64, found: 0, why: Some(Why::Slow) })));
    asked.sort_by_key(|(i, _)| *i);
    let lists = found.into_iter().enumerate().filter_map(|(i, pages)| Some((plan.ask[i].source.id, pages?))).collect();
    let (hits, unique) = same_last(merge(lists));
    Mixed { kept: want.min(unique), unique, hits, asked: asked.into_iter().map(|(_, a)| a).collect() }
}

/// Each list's first page, then each one's second…; a page found twice is kept
/// once, says who found it, and has the longer of the two texts.
pub fn merge(lists: Vec<(&'static str, Vec<Page>)>) -> Vec<Hit> {
    let mut out: Vec<Hit> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let deepest = lists.iter().map(|(_, l)| l.len()).max().unwrap_or(0);
    for rank in 0..deepest {
        for (id, list) in &lists {
            let Some(page) = list.get(rank) else { continue };
            match at.get(&page_key(&page.url)) {
                Some(&i) => {
                    if !out[i].by.iter().any(|(by, _)| by == id) {
                        out[i].by.push((id, rank));
                    }
                    if page.text.chars().count() > out[i].page.text.chars().count() {
                        out[i].page.text = page.text.clone();
                    }
                }
                None => {
                    at.insert(page_key(&page.url), out.len());
                    out.push(Hit { page: page.clone(), by: vec![(id, rank)] });
                }
            }
        }
    }
    out
}

/// Puts those that say the same as one before them last, and counts the others.
fn same_last(hits: Vec<Hit>) -> (Vec<Hit>, usize) {
    let mut said: Vec<Says> = Vec::new();
    let (mut own, again): (Vec<Hit>, Vec<Hit>) = hits.into_iter().partition(|hit| {
        let says = Says::of(&hit.page.text);
        let new = !said.iter().any(|s| s.same(&says));
        if new {
            said.push(says);
        }
        new
    });
    let unique = own.len();
    own.extend(again);
    (own, unique)
}

/// One source alone, for its Test button: how long it took and how much it found.
pub async fn test(http: &Http, ask: &Ask) -> Asked {
    let t = Instant::now();
    let got = ask_one(http, &Rests::default(), ask, "今天的新闻 latest news", 3).await;
    let (found, why) = match got {
        Ok(pages) => (pages.len(), None),
        Err(why) => (0, Some(why)),
    };
    Asked { id: ask.source.id, ms: t.elapsed().as_millis() as u64, found, why }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(url: &str, text: &str) -> Page {
        Page::new("t", url, text, "").unwrap()
    }

    #[test]
    fn pages_are_taken_in_turn_and_once() {
        let hits = merge(vec![
            ("a", vec![p("https://x.com/1", "short"), p("https://x.com/2", ""), p("https://x.com/3", "")]),
            ("b", vec![p("https://y.com/1", ""), p("http://www.x.com/1/?utm_source=b", "a longer text")]),
        ]);
        assert_eq!(hits.iter().map(|h| h.page.url.as_str()).collect::<Vec<_>>(), ["https://x.com/1", "https://y.com/1", "https://x.com/2", "https://x.com/3"]);
        assert_eq!((hits[0].by.as_slice(), hits[0].page.text.as_str()), ([("a", 0), ("b", 1)].as_slice(), "a longer text"));
        assert!(merge(vec![]).is_empty());
    }

    #[test]
    fn what_is_said_twice_goes_last() {
        let text = |n: usize| (0..60).map(|i| format!("word{} ", (i + n) * 7919 % 1000)).collect::<String>();
        let (one, two) = (text(0), text(500));
        let hits = merge(vec![("a", vec![p("https://x.com/latest", &one), p("https://x.com/v2", &one)]), ("b", vec![p("https://mirror.com/x", &one), p("https://y.com/", &two)])]);
        let (hits, unique) = same_last(hits);
        assert_eq!((hits.iter().map(|h| h.page.url.as_str()).collect::<Vec<_>>(), unique), (vec!["https://x.com/latest", "https://y.com/", "https://mirror.com/x", "https://x.com/v2"], 2));
    }
}
