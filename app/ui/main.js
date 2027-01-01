// The window. It shows what the app says (desk) and asks it for changes; what a
// search found is other people's text, so it only ever goes in as text.

const { invoke } = window.__TAURI__.core
const $ = (id) => document.getElementById(id)

let desk // strategy, asked, together, engines, clients: from the app, see src/desk.rs
let got = null // the last search; "wait" while it runs
let given = false // what an AI is given, in place of a lane for each source
let slot = null // which disc a source is being chosen for
let typing = null // the source whose key is being typed
const tried = {} // how the last test of a source went

const HOW_MANY = ["", "一家", "两家", "三家", "四家"]
const MOST = 4
const STRATEGIES = {
  both: ["中英互补", () => "两家都不用密钥，中文、英文都能搜。分数是 80 道题的实测；Keenable 的条款限制公布，所以没写。"],
  more: ["找得更全", () => desk.asked.length > 2 ? "三家一起问，多给几条，适合做调研。" : "还是这两家，多给几条。填了第三家的密钥，就三家一起问。"],
  own: ["自己搭配", () => "点色块换一家，最多四家。没有分数的，是还没测完或没测过，或条款限制公布。"],
}
/** How many results an AI is given, to choose from. */
const GIVE = [6, 10, 20]

function h(tag, props = {}, ...kids) {
  const el = document.createElement(tag)
  for (const [k, v] of Object.entries(props)) {
    if (v === undefined || v === null || v === false) continue
    if (k.startsWith("on")) el.addEventListener(k.slice(2), v)
    else el.setAttribute(k, v === true ? "" : v)
  }
  el.append(...kids.flat().filter((k) => k !== null && k !== undefined && k !== false))
  return el
}
const button = (cls, onclick, ...kids) => h("button", { type: "button", class: cls, onclick }, ...kids)
/** One of a few to choose from; `f` is what it is found by again after a redraw. */
const tab = (f, label, on, onclick) => h("button", { type: "button", "aria-pressed": String(on), "data-f": f, onclick }, label)
const points = (n) => h("span", { class: "score" }, h("b", {}, n), h("i", {}, "分"))

const engine = (id) => desk.engines.find((e) => e.id === id)
const name = (id) => engine(id).name
const seconds = (ms) => (ms < 950 ? (ms / 1000).toFixed(1) : Math.round(ms / 100) / 10) + " 秒"
const site = (url) => { try { return new URL(url).host.replace(/^www\./, "") } catch { return url } }
// with a time of day: in this computer's own
const when = (age) => (/^\d{4}-\d\d-\d\dT/.test(age) && !isNaN(new Date(age)) ? new Date(age).toLocaleString("sv-SE", { dateStyle: "short", timeStyle: "short" }) : age)
/** What a page says without its Markdown: it is only looked at here. */
const plain = (text) => text.replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/^[\s>]*#+\s*|\s#{1,6}\s/g, " ").replace(/[|`*_]{1,}|-{3,}|\\(?=\W)/g, " ").replace(/\s+/g, " ").trim()

let quietly
function say(text) {
  $("said").textContent = text
  clearTimeout(quietly)
  if (text) quietly = setTimeout(() => say(""), 7000)
}

/** Has the app do something, and shows how things are then. */
async function act(command, args) {
  let ok = true
  try {
    desk = await invoke(command, args)
    say("")
  } catch (why) {
    ok = false
    say(String(why))
    desk = await invoke("state")
  }
  render()
  return ok
}
async function refresh() {
  const now = await invoke("state")
  if (JSON.stringify(now) === JSON.stringify(desk)) return
  desk = now
  render()
}

/** Draws everything anew; what had the focus has it again. */
function render() {
  const f = document.activeElement?.dataset?.f
  home()
  clients()
  engines()
  result()
  if (f) document.querySelector(`[data-f="${f}"]`)?.focus()
}

/** The search field moves between the middle of the window and its top. */
function go(view) {
  if (document.body.dataset.view === view) return
  const change = () => {
    document.body.dataset.view = view
    if (view === "home") $("stage").after($("ask"))
    else $("bar").append($("ask"))
    $("query").focus()
  }
  if (document.startViewTransition && !matchMedia("(prefers-reduced-motion: reduce)").matches) document.startViewTransition(change)
  else change()
}

// ---- home -----------------------------------------------------------------------

function home() {
  const { asked, strategy, together } = desk, own = strategy === "own"
  $("stage").className = `n${asked.length}` + (own ? " own" : "") + ($("stage").classList.contains("new") ? " new" : "")
  $("discs").replaceChildren(...asked.map((id, i) => {
    const e = engine(id), disc = button(`disc c${i}`, () => choose(i), h("span", { class: "name" }, e.name), e.score ? points(e.score[2]) : h("span", { class: "untold" }, "暂无分数"))
    disc.dataset.f = `disc-${i}`
    disc.title = "换一家"
    disc.setAttribute("aria-label", `${e.name}${e.score ? `，单独 ${e.score[2]} 分` : ""}，点一下换一家`)
    return disc
  }))
  $("together").replaceChildren(...(together ? [`${HOW_MANY[asked.length]}合起来`, points(together)] : []))
  $("add")?.remove()
  if (own && asked.length < MOST) $("stage").append(h("button", { type: "button", id: "add", onclick: () => choose(asked.length) }, "＋ 再加一家"))

  $("strategies").replaceChildren(...Object.entries(STRATEGIES).map(([id, [label]]) => tab(`strategy-${id}`, label, id === strategy, () => act("strategy", { to: id }))))
  $("about").textContent = STRATEGIES[strategy][1]()
  const numbers = [...new Set([...GIVE, ...(desk.give ? [desk.give] : [])])].sort((a, b) => a - b)
  const select = h("select", { "data-f": "give", title: "每条大约 1000 字，给得越多越费额度", onchange: (e) => act("give", { n: Number(e.target.value) || null }) },
    h("option", { value: "" }, `${desk.usual} 条（自动）`), numbers.map((n) => h("option", { value: n }, `${n} 条`)))
  select.value = String(desk.give ?? "")
  $("give").replaceChildren("最多给 AI", select)

  const on = desk.clients.filter((c) => c.connected).length, all = desk.clients.length
  $("linked").textContent = `${on}/${all}`
  $("welcome").hidden = on > 0
  $("welcome").replaceChildren(...(all
    ? [h("p", {}, `这台电脑上有 ${all} 个 AI 客户端，都还没用上这个搜索。`), button("quiet", () => open("clients"), "自己选"), button("strong", () => connect(null, true), "全部接入")]
    : [h("p", {}, "没有找到 AI 客户端。装好 Claude Code、Codex 这类工具，再回到这里。")]))
}

// ---- a search ----------------------------------------------------------------------

async function search() {
  const query = $("query").value.trim()
  if (!query) return $("query").focus()
  const mine = (got = { wait: desk.asked })
  document.body.classList.add("asking")
  result()
  go("result")
  let answer
  try { answer = await invoke("search", { query }) } catch (why) { say(String(why)) }
  if (got !== mine) return // another was asked meanwhile
  document.body.classList.remove("asking")
  got = answer ? { ...answer, first: mine.wait } : null
  if (!got) go("home")
  result()
}

const lane = (cls, title, note, ...kids) => h("section", {}, h("div", { class: "name inks" }, h("span", { class: `ink ${cls}`, "aria-hidden": "true" }), h("h3", {}, title), h("span", { class: "num" }, note)), ...kids)
const page = (x) => h("button", { type: "button", class: "page", title: x.url, onclick: () => visit(x.url) }, h("span", {}, x.title || x.url))
const visit = (url) => invoke("visit", { url }).catch((why) => say(String(why)))
/** The colours of the sources that found it: two of them make the third. */
const inks = (ids, by) => {
  const places = by.map(([id]) => ids.indexOf(id)).sort()
  return h("span", { class: "inks", role: "img", "aria-label": "来自 " + places.map((i) => name(ids[i])).join("、") }, places.map((i) => h("span", { class: `ink c${Math.min(i, MOST - 1)}` })))
}
const from = (x, mark, ...more) => h("p", { class: "from" }, mark, h("span", { class: "site" }, [...more, site(x.url), when(x.age)].filter(Boolean).join(" · ")))

function result() {
  if (!got) return $("result").replaceChildren()
  if (got.wait) {
    return $("result").replaceChildren(
      h("div", { class: "head" }, h("h2", {}, `${HOW_MANY[got.wait.length]}一起找…`)),
      h("div", { class: "lanes" }, got.wait.map((id, i) => lane(`c${i}`, name(id), "", h("p", { class: "asking" }, "正在问")))))
  }
  const { hits, unique, kept, asked } = got
  const ids = asked.map((a) => a.id), found = asked.reduce((n, a) => n + a.found, 0)
  const title = !hits.length ? "这次没有搜到" : found === unique ? `找到 ${found} 条，没有重复` : `找到 ${found} 条，去掉重复剩 ${unique} 条`
  const show = (to) => () => { given = to; result(); document.querySelector(`[data-f="given-${to}"]`).focus() }
  const lanes = () => h("div", { class: "lanes" }, asked.map((a, i) => {
    const list = hits.map((x, n) => [x, x.by.find(([id]) => id === a.id)?.[1], n >= unique]).filter(([, place]) => place !== undefined).sort((x, y) => x[1] - y[1])
    return lane(`c${Math.min(i, MOST - 1)}`, name(a.id), (got.first.includes(a.id) ? "" : "替补 · ") + (a.found ? `${a.found} 条 · ` : "") + seconds(a.ms), a.found
      ? h("ul", {}, list.map(([x, , again]) => h("li", { class: again && "again" }, page(x), from(x, x.by.length > 1 && inks(ids, x.by), x.by.length > 1 && `${HOW_MANY[x.by.length]}都有`, again && "内容重复"))))
      : h("p", { class: "why" }, a.why ?? "没有找到结果"))
  }))
  const list = () => h("ol", { class: "given" }, hits.slice(0, kept).map((x, i) => h("li", {}, h("span", { class: "n num" }, i + 1), inks(ids, x.by), h("div", {}, page(x), from(x), x.text && h("p", { class: "text" }, plain(x.text))))))
  $("result").replaceChildren(
    h("div", { class: "head" }, h("h2", {}, title), hits.length > 0 && h("div", { class: "tabs" }, tab("given-false", "按来源", !given, show(false)), tab("given-true", `给 AI 的 ${kept} 条`, given, show(true)))),
    given && hits.length ? list() : lanes())
}

// ---- clients -------------------------------------------------------------------------

async function connect(id, on) {
  $("client-list").inert = $("connect-all").disabled = true
  await act("connect", { id, on })
  $("client-list").inert = $("connect-all").disabled = false
}

/** What a switch is for, and what it did. */
function note(c) {
  if (c.broken) return `读不懂 ${c.file}，没有改动它`
  if (c.id === "claude-desktop") {
    if (!c.connected) return "桌面版的聊天"
    const code = desk.clients.find((x) => x.id === "claude-code")
    // its Code tab has our search too, but goes by Claude Code's settings for its own
    return "重启它以后生效" + (code && !code.connected && code.quiet === false ? "。它的 Code 标签页也能用，但自带的搜索还开着，接入 Claude Code 就会关掉" : "")
  }
  if (!c.connected) return c.id === "claude-code" ? "终端，和桌面版的 Code 标签页" : ""
  return "新开的会话生效" + (c.quiet ? "，已关掉它自带的搜索" : "")
}

function clients() {
  const all = desk.clients, left = all.filter((c) => !c.connected && !c.broken)
  $("clients-about").textContent = all.length ? "打开后，它们搜索时就用混合搜索。改动前会先备份配置文件。" : "没有找到。装好 Claude Code、Codex 这类工具，再回到这里。"
  $("client-list").replaceChildren(...all.map((c) => {
    const own = c.connected && c.quiet !== null, said = note(c)
    return h("li", { title: c.file },
      h("div", { class: "who" }, h("strong", {}, c.name), said && h("small", { class: c.broken && "bad" }, said),
        own && button("link", () => act("hush", { id: c.id, off: !c.quiet }), c.quiet ? "恢复" : "关掉自带的搜索")),
      h("button", { type: "button", role: "switch", "data-f": `client-${c.id}`, "aria-checked": String(c.connected), "aria-label": `接入 ${c.name}`, disabled: c.broken && !c.connected, onclick: () => connect(c.id, !c.connected) }, h("span")))
  }))
  const b = $("connect-all")
  b.hidden = !all.length
  b.className = left.length ? "strong" : "btn"
  b.textContent = left.length ? "全部接入" : "全部断开"
  b.onclick = () => connect(null, left.length > 0)
}

// ---- engines and keys ------------------------------------------------------------------

function choose(i) {
  slot = i
  typing = null
  open("engines")
}

function engines() {
  const { asked } = desk, taken = slot !== null && asked[slot]
  $("engines-title").textContent = slot === null ? "引擎与密钥" : taken ? `把 ${name(taken)} 换成` : "再加一家"
  $("engines-about").textContent = slot === null
    ? `你搜的内容会发给正在用的搜索源${desk.strategy === "own" ? "" : "，有一家出问题时也会发给替补"}。密钥只存在这台电脑上，不会再显示出来。`
    : "分数是 80 道题的实测，满分 100。Keenable 和 Tavily 的条款限制公布，其他没有分数的还没测完或没测过。"
  const list = desk.engines, used = asked.map(engine), rest = list.filter((e) => !asked.includes(e.id))
  const group = (title, of) => of.length > 0 && h("div", { class: "group" }, h("div", { class: "heads" }, h("b", {}, title), h("span", {}, "中文"), h("span", {}, "英文")), of.map(row))
  // what is being typed outlives a change elsewhere
  const field = $("engine-list").querySelector("input"), typed = field?.dataset.id === typing ? field.value : "", focused = document.activeElement === field
  $("engine-list").replaceChildren(...[
    slot === null ? group("正在用", used) : taken && asked.length > 2 && button("btn drop", () => mix(asked.filter((id) => id !== taken)), `去掉 ${name(taken)}`),
    group("还可以选", rest.filter((e) => e.ready)),
    group("要先填密钥", rest.filter((e) => !e.ready)),
  ].filter(Boolean))
  const now = $("engine-list").querySelector("input")
  if (now) { now.value = typed; if (focused || !field) now.focus() }
}

function row(e) {
  const using = desk.asked.indexOf(e.id), opened = typing === e.id
  const facts = [e.cn && "国内", e.hasKey ? "已填密钥" : e.needsAddress ? (e.address ? "已填地址" : "要填自己的地址") : e.free && "免密钥"].filter(Boolean).join(" · ")
  const action = slot !== null && e.ready ? button("join", () => mix(Object.assign([...desk.asked], { [slot]: e.id })), "选它")
    : button("btn", () => { typing = opened ? null : e.id; engines() }, opened ? "收起" : e.needsAddress ? "填地址" : e.hasKey ? "换密钥" : "填密钥")
  const number = (n) => h("span", { class: "num" + (n ? "" : " none") }, n ?? "–")
  const t = tried[e.id]
  const next = using >= 0 || slot !== null ? "" : desk.strategy === "own" ? "想让它一起问，回首页点色块选它。" : "它现在是替补，想让它一起问，用「自己搭配」。"
  return h("div", { class: "engine", "data-id": e.id },
    h("div", { class: "who" }, using >= 0 && h("span", { class: `ink c${using}`, "aria-hidden": "true" }), h("div", {}, h("strong", {}, e.name), facts && h("small", {}, facts))),
    number(e.score?.[0]), number(e.score?.[1]), action,
    opened && h("form", { onsubmit: (ev) => { ev.preventDefault(); save(e, ev.target.querySelector("input").value) } },
      h("input", { class: e.needsAddress ? "" : "key", "data-id": e.id, "aria-label": e.needsAddress ? `${e.name} 的地址` : `${e.name} 的密钥`, placeholder: e.needsAddress ? e.address ?? "http://192.168.1.5:8080" : e.hasKey ? "已填，粘贴新的可以换掉" : "粘贴密钥", autocomplete: "off", autocapitalize: "off", spellcheck: "false" }),
      button("strong", (ev) => ev.target.form.requestSubmit(), "保存并测试"),
      button("link", () => visit(e.keys), e.needsAddress ? "怎么搭一个" : "去拿密钥"),
      (e.hasKey || e.address) && button("link", () => forget(e), e.needsAddress ? "删掉地址" : "删掉密钥"),
      t && h("p", { class: "tried" + (t.why ? " bad" : ""), role: "status" }, t.wait ? "正在测试…" : t.why ? `测试没通过：${t.why}` : `测试通过，${seconds(t.ms)}找到 ${t.found} 条。${next}`)))
}

async function save(e, value) {
  // nothing typed: test what is there
  if (value.trim() && !(await act(e.needsAddress ? "address" : "key", e.needsAddress ? { id: e.id, address: value } : { id: e.id, key: value }))) return
  if (value.trim()) $("engine-list").querySelector("input").value = ""
  tried[e.id] = { wait: true }
  engines()
  tried[e.id] = await invoke("test", { id: e.id })
  engines()
}
async function forget(e) {
  delete tried[e.id]
  await act(e.needsAddress ? "address" : "key", e.needsAddress ? { id: e.id, address: "" } : { id: e.id, key: "" })
}
async function mix(ids) {
  if (await act("own", { ids })) $("engines").close()
}

// ---- all together ------------------------------------------------------------------------

function open(id) {
  render()
  $(id).showModal()
  $(id).focus() // the drawer, not the first button in it
}
$("open-engines").onclick = () => { slot = typing = null; open("engines") }
$("open-clients").onclick = () => open("clients")
$("ask").onsubmit = (e) => { e.preventDefault(); search() }
$("mark").onclick = () => { got = null; document.body.classList.remove("asking"); go("home") }
for (const d of document.querySelectorAll("dialog")) {
  d.querySelector("[data-close]").onclick = () => d.close()
  d.onclick = (e) => { if (e.target === d && e.clientX < d.getBoundingClientRect().left) d.close() } // beside the drawer
}
addEventListener("contextmenu", (e) => { if (!e.target.closest("input") && !String(getSelection())) e.preventDefault() })
// a client may have been installed or changed meanwhile
addEventListener("focus", refresh)
window.__TAURI__.event.listen("changed", refresh)

desk = await invoke("state")
$("stage").classList.add("new")
render()
$("query").focus()
setTimeout(() => $("stage").classList.remove("new"), 1200)
