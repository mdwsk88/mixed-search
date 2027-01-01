#!/usr/bin/env python3
"""The 80-question test: what each search engine found, alone and mixed.

  python3 bench/bench.py                      the tables in bench/README.md, from the saved results
  python3 bench/bench.py grade found.json     grades your own results, for bench/results/<engine>.json

found.json holds what an engine answered: {"A1": [{"url": "https://…", "text": "title and excerpt"}, …], …},
best first. What it answered isn't kept: only whether each page is from a site that should be found, whether
the answer was in its text, and a short hash of its address, to know a page that two engines found.
"""
import hashlib, json, re, sys
from itertools import zip_longest
from math import comb
from pathlib import Path
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
QUESTIONS = {q["id"]: q for q in json.loads((HERE / "questions.json").read_text("utf-8"))}
TOP = 6  # results asked of each engine, and given in all
FULL = sum(1 + bool(q["answer"]) for q in QUESTIONS.values())


def same(url):
    return re.sub(r"[#?].*$", "", url).rstrip("/").lower().replace("http://", "https://")


def grade(pages, question):
    """One point for a site that should be found, one for the answer. The question's own words don't count as one."""
    asked = re.compile(re.escape(question["q"]), re.I)
    out = []
    for p in pages[:TOP]:
        host = urlsplit(p["url"]).hostname or ""
        site = any(host == s or host.endswith("." + s) for s in question["sites"])
        answer = bool(question["answer"] and re.search(question["answer"], asked.sub(" ", p["text"]), re.I))
        out.append({"page": hashlib.sha256(same(p["url"]).encode()).hexdigest()[:10], "site": site, "answer": answer})
    return out


def mix(lists, keep=TOP):
    """In turn from each: every engine's first, then every engine's second. A page two of them found is kept once."""
    seen, out = set(), []
    for row in zip_longest(*lists):
        for page in row:
            if page and page["page"] not in seen:
                seen.add(page["page"])
                out.append(page)
    return out[:keep]


def points(pages):
    return any(p["site"] for p in pages) + any(p["answer"] for p in pages)


def score(engines, keep=TOP):
    return {i: points(mix([RESULTS[e].get(i, []) for e in engines], keep)) for i in QUESTIONS}


def percent(got, which=lambda q: True):
    ids = [i for i, q in QUESTIONS.items() if which(q)]
    return round(100 * sum(got[i] for i in ids) / sum(1 + bool(QUESTIONS[i]["answer"]) for i in ids))


def chance(wins, losses):
    """How often luck alone would be this lopsided: a two-sided sign test."""
    n = wins + losses
    return min(1, 2 * sum(comb(n, i) for i in range(min(wins, losses) + 1)) / 2**n)


def tables():
    combos = [["parallel", "you"], ["you", "parallel"], ["deepseek", "you"], ["deepseek", "parallel"], ["parallel"], ["you"], ["deepseek"]]
    print(f"| Asked | Points of {FULL} | Chinese | English | All | Without news |\n| --- | --- | --- | --- | --- | --- |")
    for c in combos:
        got = score(c)
        cells = [sum(got.values()), percent(got, lambda q: q["lang"] == "zh"), percent(got, lambda q: q["lang"] == "en"), percent(got), percent(got, lambda q: not q["news"])]
        print(f"| {' + '.join(c)} | " + " | ".join(map(str, cells)) + " |")
    print("\n| parallel + you against | Better | Worse | By luck |\n| --- | --- | --- | --- |")
    both = score(combos[0])
    for c in combos[4:]:
        one = score(c)
        wins, losses = sum(both[i] > one[i] for i in one), sum(both[i] < one[i] for i in one)
        print(f"| {c[0]} | {wins} | {losses} | {chance(wins, losses):.3f} |")


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "grade":
        found = json.loads(Path(sys.argv[2]).read_text("utf-8"))
        rows = (f"  {json.dumps(i)}: {json.dumps(grade(found.get(i, []), q))}" for i, q in QUESTIONS.items())
        print("{\n" + ",\n".join(rows) + "\n}")
    elif len(sys.argv) == 1:
        RESULTS = {f.stem: json.loads(f.read_text("utf-8")) for f in sorted((HERE / "results").glob("*.json"))}
        tables()
    else:
        sys.exit(__doc__)
