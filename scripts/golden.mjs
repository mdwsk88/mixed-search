// Writes crates/core/tests/golden/sources.json: what the JavaScript adapters of magpie-search-mix (MIT)
// ask each source, and the pages they read from a sample reply. The Rust ones must do the same.
// node scripts/golden.mjs <folder of magpie-search-mix>
import fs from "node:fs"
import path from "node:path"
import { pathToFileURL } from "node:url"
const root = path.resolve(process.argv[2]), at = (f) => pathToFileURL(path.join(root, "src", f)).href
const { VENDORS, baseOf } = await import(at("vendors.js"))
const hit = (o = {}) => ({ title: "双向 <b>同步</b> &amp; 绑定", url: "https://Example.com/a/?utm_source=x&id=1", ...o })
const bad = [{ title: "ftp", url: "ftp://example.com/x" }, { title: "login", url: "https://u:p@example.com/" }]
const long = "长".repeat(1600)
const reply = {
  tavily: { results: [hit({ content: "正文 <em>一</em>" }), { title: "", url: "https://example.com/b", content: long, published_date: "2026-12-01" }] },
  brave: { web: { results: [hit({ description: "d &lt;x&gt; &#20013;&#x6587;", page_age: "2026-11-02" })] } },
  exa: { results: [hit({ text: "t", publishedDate: "2026-01-02" }), { title: "s", url: "https://example.com/s", summary: "sum" }] },
  firecrawl: { data: { web: [hit({ markdown: "md" }), { title: "d", url: "https://example.com/d", description: "desc" }] } },
  you: { results: { web: [hit({ snippets: ["一", "二"], page_age: "2026-10-10T00:00:00" }), { title: "x", url: "https://example.com/x", description: "only" }], news: [{ title: "n", url: "https://example.com/n", snippets: [] , description: "nd" }] } },
  deepseek: { results: [hit({ summary: "摘要", date: "2026-12-12" })] },
  volcengine: { Result: { WebResults: [{ Title: "t", Url: "https://example.com/v", Summary: "  ", Snippet: "sn", PublishTime: "1970-01-01T08:00:00+08:00" }, { Title: "u", Url: "https://example.com/w", Summary: "su", PublishTime: "2026-09-09" }] } },
  wsa: { Response: { Pages: [JSON.stringify({ title: "同题", url: "https://example.com/q", passage: "同题", content: "正文", date: "2026-08-08" }), "not json", JSON.stringify({ title: "b", url: "https://example.com/r", passage: "段落" })] } },
  searxng: { results: [hit({ content: "c", publishedDate: "2026-07-07" })] },
  anysearch: { code: 0, data: { results: [hit({ content: "c" }), { title: "s", url: "https://example.com/s", snippet: "sn" }, ...bad] } },
  bocha: { code: 200, data: { webPages: { value: [{ name: "n", url: "https://example.com/n", snippet: "s", datePublished: "2026-06-06" }, { name: "m", url: "https://example.com/m", snippet: "s", dateLastCrawled: "2026-05-05" }, ...bad] } } },
  jina: { code: 200, status: 20000, data: [hit({ description: "d", publishedTime: "2026-04-04" }), ...bad] },
  kagi: { data: { search: [hit({ snippet: "s", time: "2026-03-03" }), ...bad] } },
  keenable: { results: [hit({ snippet: "s", published_at: "2026-02-02" }), { title: "d", url: "https://example.com/d", description: "desc" }] },
  linkup: { results: [{ name: "n", url: "https://example.com/n", content: "c", type: "text" }, { name: "i", url: "https://example.com/i.png", type: "image" }] },
  metaso: { webpages: [{ title: "t", link: "https://example.com/l", snippet: "s", date: "2026-01-01" }, { title: "u", url: "https://example.com/u", content: "c" }] },
  moonshot: { search_results: [hit({ snippet: "s", date: "2025-12-12" })] },
  ollama: { results: [hit({ content: "c" })] },
  perplexity: { results: [hit({ snippet: "s", last_updated: "2025-11-11" })] },
  querit: { error_code: 200, results: { result: [hit({ snippet: "s", page_age: "2025-10-10" }), { title: "z", url: "https://example.com/z", sentence: ["甲", "乙"] }] } },
  serpapi: { search_metadata: { status: "Success" }, organic_results: [{ title: "t", link: "https://example.com/t", snippet: "s", date: "2025-09-09" }] },
  serper: { organic: [{ title: "t", link: "https://example.com/t", snippet: "s", date: "2 days ago" }] },
  stepfun: { results: [hit({ snippet: "s", time: "2025-08-08" }), { title: "c", url: "https://example.com/c", content: "co" }] },
  zai: { search_result: [{ title: "t", link: "https://example.com/t", content: "c", publish_date: "2025-07-07" }] },
  search1api: { results: [{ title: "t", link: "https://example.com/t", snippet: "s", published_date: "2025-06-06" }] },
  parallel: { results: [hit({ excerpts: ["甲", "乙"], publish_date: "2025-05-05" })] },
  tinyfish: { results: [hit({ snippet: "s", date: "2025-04-04" }), ...bad] },
}
reply["moonshot-cn"] = reply.moonshot; reply.zhipu = reply.zai
const Q = "鸿蒙 ArkTS 双向同步 & <装饰器> " + "很长的问题 ".repeat(30), out = []
for (const [id, v] of Object.entries(VENDORS)) {
  if (id.endsWith("-coding")) continue // they talk MCP with a session: tests/mcp_source.rs
  for (const [key, url, n, query] of [["k-1", "", 6, Q], ["", "", 6, "short one"], ["k-1", "https://gw.example.com/base/", 12, "with own address"]]) {
    if (!key && !v.keyOptional || !url && v.needsURL) continue
    if (!key && ["parallel", "tinyfish"].includes(id)) continue // MCP too
    let seen; const base = baseOf({ vendor: id, url })
    const fetchImpl = async (u, init) => { seen = { method: init.method, url: String(u), headers: init.headers, body: init.body ? JSON.parse(init.body) : null }; return new Response(JSON.stringify(reply[id]), { headers: { "content-type": "application/json" } }) }
    let pages
    if (v.execute) pages = await v.execute({ base, key, query, n, url, fetchImpl })
    else { const r = v.request({ base, key, query, n, url }); await fetchImpl(r.url, r.init); pages = v.pages(reply[id]) }
    const headers = Object.fromEntries(Object.entries(seen.headers).map(([k, x]) => [k.toLowerCase(), k === "X-Keenable-Title" ? "mixed-search" : x]).filter(([k]) => !["user-agent", "accept"].includes(k)).sort())
    out.push({ id, key, own: url, n, query, request: { ...seen, headers }, reply: reply[id], pages: pages.slice(0, n) })
  }
}
const f = new URL("../crates/core/tests/golden/sources.json", import.meta.url); fs.writeFileSync(f, JSON.stringify(out, null, 1) + "\n"); console.log(out.length, "cases,", new Set(out.map((c) => c.id)).size, "sources")
