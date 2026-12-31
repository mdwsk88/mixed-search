# 混合搜索

[English](README.md)

给电脑上的 AI 客户端装上同一个搜索：每次同时问两家以上的搜索源，去掉重复，一起交给 AI。默认的两家都不用密钥，打开就能用。

目前只有 Apple 芯片的 Mac 版。

![首页：每家单独多少分、合起来多少分，下面是搜索框](docs/home.png)

## 能做什么

- **一键接入 AI 客户端。** 自动找出你装了哪些（Claude Code、Codex、Claude Desktop、Cursor、Antigravity、OpenCode、Kimi Code、WorkBuddy、Gemini CLI、GitHub Copilot CLI、VS Code、Windsurf、Devin、Kiro、Factory Droid、Junie），每个一个开关。改配置前先备份，只动自己那一条。
- **几家一起问。** 一共 31 家可选。两家都找到的网页只给一次；换了网址、内容一样的也只给一次。
- **一家出问题不耽误。** 限流、太慢或没找到时，换别家顶上。
- **看得见过程。** 可以看每家各给了什么、哪些是几家都有的，也可以看 AI 实际拿到了什么。
- **搭配值不值，有分数。** 测过的搜索源，单独多少分、随便怎么搭合起来多少分，都直接显示。

![一次搜索：每家找到的并排放](docs/result.png)

## 三种策略

| | 问谁 | 默认给 AI 几条 |
| --- | --- | --- |
| 中英互补（默认） | Keenable + Parallel，实测中文分和英文分最高的两家 | 最多 6 条 |
| 找得更全 | 同样两家；填了别家的密钥，就三家一起问 | 最多 10 条 |
| 自己搭配 | 自己挑 2 到 4 家 | 最多 10 条 |

条数可以改成 6、10 或 20，AI 需要更多时也能自己要。

## 为什么要几家一起问

小测试：80 道有明确答案的题，中文 34、英文 46，每家给 6 条。分数是「该找到的找到了多少」，满分 100。

| 问谁 | 中文 | 英文 | 合计 |
| --- | --- | --- | --- |
| **Keenable + Parallel，合成 6 条** | 95 | 100 | **98** |
| Parallel | 91 | 95 | 93 |
| Keenable | 92 | 93 | 93 |
| You.com | 88 | 93 | 90 |
| Tavily | 81 | 89 | 86 |
| DeepSeek | 86 | 73 | 79 |

2026 年 10 月和 12 月测的。其余搜索源还没测过，应用里不给它们标分数。

## 安装

1. 到 [Releases](https://github.com/mdwsk88/mixed-search/releases) 下载 dmg，打开后把应用拖进「应用程序」。
2. 第一次从「应用程序」文件夹里打开：macOS 26 的程序列表要等它打开过一次才会显示。应用没有经过苹果公证，会被 macOS 拦住，到「系统设置 › 隐私与安全性」往下找到它，点「仍要打开」。
3. 点「全部接入」，或者「自己选」。新开的会话生效；Claude Desktop 要重启一次。

接入 Claude Code 或 Codex 时，会同时关掉它们自带的搜索，这样 AI 才会用这个。点「恢复」或断开，自带的就回来了。

## 使用前知道

- **隐私。** 搜索内容会发给正在用的搜索源；其中一家出问题时，也会发给顶上来的那家。密钥只存在你的电脑上，文件仅本人可读（`~/Library/Application Support/MixedSearch/keys.json`）。
- **测到什么程度。** Claude Code 和 Claude Desktop 真机用过；其他客户端按各自文档写好了配置，没有逐个真机试。要密钥的搜索源只用录好的回答核对过，没用真密钥测。
- **很小。** 每个 AI 会话都会启动一个搜索程序，占 6 MB 内存，6 毫秒就能应答。
- **卸载。** 先点「全部断开」，会把客户端自带的搜索一起恢复；再删掉应用和 `~/Library/Application Support/MixedSearch`。

## 自己构建

需要 [Rust](https://rustup.rs)（开发时用的是 1.101）和 Xcode 命令行工具：

```bash
cargo test --workspace
scripts/bundle.sh   # 生成 dist/混合搜索.app
```

`crates/core` 是搜索源、合并和客户端配置；`crates/mcp` 是客户端启动的 MCP 程序；`app` 是窗口，用 Tauri 做的。

## 许可

MIT。各家搜索源的写法移植自 magpie-search-mix 和 magpie，见 [NOTICE.md](NOTICE.md)。应用里用到的开源组件，许可证都在应用内的 `Contents/Resources/LICENSES.txt`。
