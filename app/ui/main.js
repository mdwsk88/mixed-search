// The window. It shows what the app says (desk) and asks it for changes; what a
// search found is other people's text, so it only ever goes in as text.

const { invoke } = window.__TAURI__.core
const $ = (id) => document.getElementById(id)

let desk // strategy, asked, engines, clients: from the app, see src/desk.rs
let got = null // the last search; "wait" while it runs
let fused = false // what an AI is given, in place of a lane for each source
let slot = null // which circle a source is being chosen for
let typing = null // the source whose key is being typed
let tried = {} // how the last test of a source went

const HOW_MANY = ["", "一家", "两家", "三家", "四家"]
const MOST = 4
const STRATEGIES = {
  both: ["中英互补", () => "中文分最高的和英文分最高的一起问。80 道题实测 98 分，只问一家最高 93 分。"],
  more: ["找得更全", () => desk.asked.length > 2 ? "三家一起问，多给一些。适合做调研。" : "同样这两家，多给一些。再填一家的密钥，就三家一起问。"],
  own: ["自己搭配", () => "点圆圈换一家，至少两家。"],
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

const engine = (id) => desk.engines.find((e) => e.id === id)
const name = (id) => engine(id).name
const seconds = (ms) => (ms < 950 ? (ms / 1000).toFixed(1) : Math.round(ms / 100) / 10) + " 秒"
const site = (url) => { try { return new URL(url).host.replace(/^www\./, "") } catch { return url } }
/** The colour of a source: that of its circle. */
const colour = (ids, id) => "c" + Math.min(ids.indexOf(id), MOST - 1)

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

// ---- home -----------------------------------------------------------------------

function home() {
  const { asked, strategy } = desk, own = strategy === "own"
  $("circles").className = `n${asked.length}` + (own ? " own" : "")
  $("circles").replaceChildren(
    ...asked.map((id, i) => {
      const over = i < asked.length - 1
      const circle = button(`circle c${i}` + (over ? " over" : ""), () => choose(i),
        h("small", {}, praise(engine(id), own)), h("strong", {}, name(id)), h("small", { class: "swap" }, "换一家"), over && h("span", { class: "merge" }, "合并"))
      circle.style.zIndex = asked.length - i
      circle.setAttribute("aria-label", `${name(id)}，点一下换一家`)
      circle.dataset.f = `circle-${i}`
      return circle
    }),
    ...(own && asked.length < MOST ? [button("more", () => choose(asked.length), "＋ 再加一家")] : []),
  )
  $("headline").textContent = `一次搜索，${HOW_MANY[asked.length]}一起找`
  $("strategies").replaceChildren(...Object.entries(STRATEGIES).map(([id, [label]]) => {
    const b = button("", () => act("strategy", { to: id }), label)
    b.setAttribute("aria-pressed", id === strategy)
    b.dataset.f = `strategy-${id}`
    return b
  }))
  $("about").textContent = STRATEGIES[strategy][1]()
  const chosen = desk.give ?? "", numbers = [...new Set([...GIVE, ...(desk.give ? [desk.give] : [])])].sort((a, b) => a - b)
  const select = h("select", { "data-f": "give", onchange: (e) => act("give", { n: Number(e.target.value) || null }) },
    h("option", { value: "" }, `自动（${desk.usual} 条）`), numbers.map((n) => h("option", { value: n }, `${n} 条`)))
  select.value = String(chosen)
  $("give").replaceChildren("每次最多给 AI", select, "每条约 1000 字")
  $("mode").textContent = `策略：${STRATEGIES[strategy][0]}`

  const on = desk.clients.filter((c) => c.connected).length, all = desk.clients.length
  $("linked").textContent = `${on}/${all}`
  $("welcome").hidden = on > 0
  $("welcome").replaceChildren(...(all
    ? [h("p", {}, `检测到 ${all} 个 AI 客户端，都还没接入。接入后，它们搜索时就会${HOW_MANY[asked.length]}一起问。`), button("edge small", () => open("clients"), "自己选"), button("solid", () => connect(null, true), "全部接入")]
    : [h("p", {}, "没有检测到 AI 客户端。装好 Claude Code、Codex 这类工具，再回到这里。")]))
}

/** Why a source is in the mix, in a few words. */
function praise(e, plain) {
  if (e.best && !plain) return e.best === "zh" ? `中文最高 ${e.score[0]} 分` : `英文最高 ${e.score[1]} 分`
  return e.score ? [h("span", {}, `中文 ${e.score[0]}`), h("span", {}, `英文 ${e.score[1]}`)] : e.cn ? "国内" : "没测过分"
}

// ---- a search ----------------------------------------------------------------------

async function search() {
  const query = $("query").value.trim()
  if (!query) return $("query").focus()
  const mine = (got = { wait: desk.asked, query })
  document.body.dataset.view = "result"
  result()
  let answer
  try { answer = await invoke("search", { query }) } catch (why) { say(String(why)) }
  if (got !== mine) return // another was asked meanwhile
  got = answer ? { ...answer, first: mine.wait } : null
  if (!got) document.body.dataset.view = "home"
  result()
}

function result() {
  if (!got) return $("result").replaceChildren()
  if (got.wait) {
    return $("result").replaceChildren(
      h("div", { class: "head" }, h("h2", {}, `正在问 ${got.wait.map(name).join("、")}…`)),
      h("div", { class: "lanes" }, got.wait.map((id, i) => lane(`c${i}`, name(id), "", h("div", { "aria-hidden": "true" }, Array.from({ length: 6 }, () => h("div", { class: "wait" })))))))
  }
  const { hits, unique, kept, asked } = got
  const ids = asked.map((a) => a.id), found = asked.reduce((n, a) => n + a.found, 0), same = found - unique, gave = asked.filter((a) => a.found).length
  const title = !hits.length ? "这次没有搜到" : `${HOW_MANY[gave] ?? gave + " 家"}找到 ${found} 条，${same ? `${same} 条重复` : "没有重复"}`
  const pick = (label, on, to) => { const b = button("", () => { fused = to; result() }, label); b.setAttribute("aria-pressed", on); return b }
  const lanes = () => h("div", { class: "lanes" }, asked.map((a) => {
    const list = hits.map((x) => [x, x.by.find(([id]) => id === a.id)?.[1]]).filter(([, place]) => place !== undefined).sort((x, y) => x[1] - y[1])
    return lane(colour(ids, a.id), name(a.id), (got.first.includes(a.id) ? "" : "替补，") + (a.found ? `${a.found} 条，` : "") + seconds(a.ms), a.found
      ? h("ul", {}, list.map(([x]) => h("li", {}, page(x), from(x, hits.indexOf(x) >= unique && "内容重复"))))
      : h("p", { class: "why" }, a.why ?? "没有找到结果"))
  }))
  const given = () => h("ol", { class: "fused" }, hits.slice(0, kept).map((x, i) => h("li", {},
    h("span", { class: "n num" }, i + 1),
    h("span", { class: "dots", role: "img", "aria-label": "来自 " + x.by.map(([id]) => name(id)).join("、") }, x.by.map(([id]) => h("span", { class: "dot " + colour(ids, id) }))),
    h("div", { class: "what" }, page(x), from(x), x.text && h("p", { class: "text" }, x.text)))))
  $("result").replaceChildren(
    h("div", { class: "head" }, h("h2", {}, title), hits.length > 0 && h("div", { class: "pick" }, pick("按来源分开", !fused, false), pick(`AI 看到的 ${kept} 条`, fused, true))),
    fused && hits.length ? given() : lanes())
}
const lane = (cls, title, note, ...kids) => h("section", { class: cls }, h("div", { class: "name" }, h("span", { class: "dot", "aria-hidden": "true" }), h("h3", {}, title), h("span", { class: "muted num" }, note)), ...kids)
const page = (x) => h("button", { type: "button", class: "page", title: x.url, onclick: () => visit(x.url) }, x.title || x.url)
const from = (x, more) => h("div", { class: "site" }, [site(x.url), when(x.age), more].filter(Boolean).join(" · "))
// with a time of day: in this computer's own
const when = (age) => (/^\d{4}-\d\d-\d\dT/.test(age) && !isNaN(new Date(age)) ? new Date(age).toLocaleString("sv-SE", { dateStyle: "short", timeStyle: "short" }) : age)
const visit = (url) => invoke("visit", { url }).catch((why) => say(String(why)))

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
  $("clients-about").textContent = all.length ? `检测到 ${all.length} 个。改动前会先备份它们的配置文件。` : "没有检测到。装好 Claude Code、Codex 这类工具，再回到这里。"
  $("client-list").replaceChildren(...all.map((c) => {
    const own = c.connected && c.quiet !== null
    return h("li", { title: c.file },
      h("div", { class: "who" }, h("strong", {}, c.name), h("small", { class: c.broken && "bad" }, note(c)),
        own && button("link", () => act("hush", { id: c.id, off: !c.quiet }), c.quiet ? "恢复" : "关掉自带的搜索")),
      h("button", { type: "button", role: "switch", "data-f": `client-${c.id}`, "aria-checked": String(c.connected), "aria-label": `接入 ${c.name}`, disabled: c.broken && !c.connected, onclick: () => connect(c.id, !c.connected) }, h("span")))
  }))
  const b = $("connect-all")
  b.hidden = !all.length
  b.className = left.length ? "solid" : "edge"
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
  $("engines-title").textContent = slot === null ? "引擎和密钥" : taken ? `把 ${name(taken)} 换成` : "再加一家"
  $("engines-about").textContent = slot === null ? `你搜的内容会发给正在用的搜索源${desk.strategy === "own" ? "" : "，有一家出问题时也会发给替补"}。密钥只存在这台电脑上，不会再显示出来。` : "分数来自 80 道题的实测，满分 100。没有分数的还没测过。"
  const list = desk.engines, used = list.filter((e) => asked.includes(e.id)).sort((a, b) => asked.indexOf(a.id) - asked.indexOf(b.id))
  const rest = list.filter((e) => !asked.includes(e.id))
  const group = (title, of) => (of.length ? [h("h3", {}, title), ...of.map(row)] : [])
  // what is being typed outlives a change elsewhere
  const field = $("engine-list").querySelector("input"), typed = field?.dataset.id === typing ? field.value : "", focused = document.activeElement === field
  $("engine-list").replaceChildren(
    ...(slot === null ? group("正在用", used) : taken && asked.length > 2 ? [button("edge small drop", () => mix(asked.filter((id) => id !== taken)), `去掉 ${name(taken)}`)] : []),
    ...group("还可以选", rest.filter((e) => e.ready)),
    ...group("要先填密钥", rest.filter((e) => !e.ready)))
  const now = $("engine-list").querySelector("input")
  if (now) { now.value = typed; if (focused || !field) now.focus() }
}

function row(e) {
  const using = desk.asked.indexOf(e.id), opened = typing === e.id
  const facts = [e.cn && "国内", e.hasKey ? "已填密钥" : e.needsAddress ? (e.address ? "已填地址" : "要填自己的地址") : e.free ? "免密钥" : "", e.score && `中文 ${e.score[0]} 分，英文 ${e.score[1]} 分`].filter(Boolean)
  const toggle = () => { typing = opened ? null : e.id; engines() }
  const action = slot !== null && e.ready ? button("solid", () => mix(Object.assign([...desk.asked], { [slot]: e.id })), "选它")
    : button("edge small", toggle, opened ? "收起" : e.needsAddress ? "填地址" : e.hasKey ? "换密钥" : "填密钥")
  const t = tried[e.id]
  return h("div", { class: "engine" + (using >= 0 ? ` c${using}` : "") },
    h("div", { class: "row" }, using >= 0 && h("span", { class: "dot", "aria-hidden": "true" }), h("div", { class: "who" }, h("strong", {}, e.name), h("small", {}, facts.join(" · "))), action),
    opened && h("form", { onsubmit: (ev) => { ev.preventDefault(); save(e, ev.target.querySelector("input").value) } },
      h("input", { class: e.needsAddress ? "" : "key", "data-id": e.id, "aria-label": e.needsAddress ? `${e.name} 的地址` : `${e.name} 的密钥`, placeholder: e.needsAddress ? e.address ?? "http://192.168.1.5:8080" : e.hasKey ? "已填，粘贴新的可以换掉" : "粘贴密钥", autocomplete: "off", autocapitalize: "off", spellcheck: "false" }),
      button("solid", (ev) => ev.target.form.requestSubmit(), "保存并测试"),
      button("link", () => visit(e.keys), e.needsAddress ? "怎么搭一个" : "去拿密钥"),
      (e.hasKey || e.address) && button("link", () => forget(e), e.needsAddress ? "删掉地址" : "删掉密钥"),
      t && h("p", { class: "tried" + (t.why ? " bad" : ""), role: "status" }, t.wait ? "正在测试…" : t.why ? `测试没通过：${t.why}` : `测试通过，${seconds(t.ms)}找到 ${t.found} 条。` + (using >= 0 || slot !== null ? "" : desk.strategy === "own" ? "想让它一起问，回主界面点圆圈选它。" : "它现在是替补，想让它一起问，用「自己搭配」。"))))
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
$("mode").onclick = () => { got = null; document.body.dataset.view = "home"; render() }
for (const d of document.querySelectorAll("dialog")) {
  d.querySelector("[data-close]").onclick = () => d.close()
  d.onclick = (e) => { if (e.target === d && e.clientX < d.getBoundingClientRect().left) d.close() } // beside the drawer
}
addEventListener("contextmenu", (e) => { if (!e.target.closest("input") && !String(getSelection())) e.preventDefault() })
// a client may have been installed or changed meanwhile
addEventListener("focus", refresh)
window.__TAURI__.event.listen("changed", refresh)

desk = await invoke("state")
render()
$("query").focus()
