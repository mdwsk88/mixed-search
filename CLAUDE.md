混合搜索

桌面应用：检测电脑上的 AI 客户端（Claude Code、Codex 等），一键装上一个 MCP 搜索程序；每次搜索同时问几家搜索源，去重后交给 AI。

## 已定的事
- 至少两家搜索源是核心设计，不放宽。
- 界面大道至简，浅色。主意只有一个：两片透明的颜色叠出第三色（藤黄 + 花青 = 草绿），每家单独的分数写在自己的颜色里，合起来的分数写在叠色里，不写口号。搜索框放在图的下面，不和图重叠：重叠看着像页面错乱。
- 颜色有含义：每家一色，叠出的绿色只用来表示「合起来」（选中的策略、已接入、两家都有）。深色实心按钮一个画面最多两个。
- 用 Rust：每个 AI 会话都会起一个搜索进程，要小、要快。

## 结构
- `crates/core`：搜索源、合并、配置、客户端检测和接入。全部逻辑都在这里。
- `crates/mcp`：客户端启动的 MCP 程序，标准输入输出，只有一个工具 `web_search`。
- `app`：Tauri 2 窗口。`src/desk.rs` 是逻辑，`src/main.rs` 只是命令表，`ui/` 是没有框架的网页。
- 数据在 `~/Library/Application Support/MixedSearch`（`MIXED_SEARCH_HOME` 可改）：`settings.json`、`keys.json`（仅本人可读）、`bin/`（MCP 程序的副本，客户端指向它）、`backups/`（改客户端配置前的备份，各留 5 份）。

## 规矩
- 密钥不打印、不记日志、不进报错，也不传给窗口（窗口只知道「有没有」）。
- 搜索结果是别人写的文字，界面里只用 textContent 放进去。
- 改客户端配置只动自己那一条，注释和格式不变；读不懂的文件不碰。
- 接入时关掉客户端自带的搜索（Claude Code、Codex），断开时恢复。
- Claude Desktop 会把 `claude_desktop_config.json` 里的 MCP 带进它的 Code 标签页，终端的 `claude` 不读这份文件。它的 Code 标签页自带的搜索由 `~/.claude/settings.json` 管，只随「Claude Code」那一行开关。网关模式另有一份 `Claude-3p` 配置，接入时一起写。
- 界面上的分数只写实测过的，没测过就不写。搭配的分数在 `sources.rs` 的 `TOGETHER`，是各种顺序的平均。
- 界面改完要在真窗口里看，不能只看 Chrome：WebKit 不会截断按钮自身的行数，要套一层 `span`。
- 安装包的窗口由 `scripts/dmg.py` 直接写，不让 Finder 代写：它会把用户名和本机路径写进去。背景图只用旧的 alias 记录，多加一条 bookmark，macOS 26 就不显示图。Finder 开着路径栏时会盖住窗口最下面 28 点，那里不放字。
- macOS 26 的程序列表不显示刚从 dmg 拖进来的程序，要打开过一次才有。空程序、普通 dmg、带证书签名都一样，不是我们能修的，所以安装窗口和 README 都写了第一次从文件夹里打开。
- 和 JS 版对照请求时，不要滤掉看似无关的请求头：Keenable 免密钥时没有 `X-Keenable-Title` 就拒绝，当初正是被滤掉才没发现。

## 数字从哪来
80 道有明确答案的题（中文 34、英文 46，满分 147）：找到该找的网站 1 分，问具体事实的再加 1 分。每家 6 条，2026 年 10 月和 12 月测。
- 「自动」给 6 条或 10 条：默认两家给 6 条就接近上限，其他搭配要 10 条。
- 内容去重：正文重叠八成以上算同一内容，33 题里认出 48 条重复，一分没掉；放到七成会把两个版本的文档当成一篇。

题目、每题结果和算分脚本都在 `bench/`，`python3 bench/bench.py` 重算。只放判分和网址的短码，不放搜索返回的内容。改 README 或应用里的分数前先重算。Keenable 和 Tavily 的条款限制公布评测结果，所以应用、README 和 `bench/` 里都没有它们的分数，也没有含它们的搭配的分数；拿到授权再加。

## 命令
```bash
export PATH=$HOME/.cargo/bin:$PATH
cargo test --workspace
scripts/bundle.sh                         # 打包到 dist/：混合搜索.app，和给别人下载的 dmg
MIXED_SEARCH_SIGN=<证书> scripts/bundle.sh   # 用自己的证书签名，只给本机用：证书里有真名，所以不出 dmg
node scripts/golden.mjs <magpie-search-mix 的文件夹>   # 重新生成和 JS 版的对照数据
```
