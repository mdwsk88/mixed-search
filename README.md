# Mixed Search

[中文说明](README.zh-CN.md)

One search for all the AI clients on your computer. Each search asks two or more search engines at once and gives the AI their results together, with the repeats taken out. The two engines it starts with need no key, so it works as soon as you open it.

A small app for Macs with Apple silicon. Its window is in Chinese (混合搜索).

![The window: what each engine scores alone, what they score together, and a search box](docs/home.png)

## What it does

- **Connects your AI clients.** It finds the ones you have (Claude Code, Codex, Claude Desktop, Cursor, Antigravity, OpenCode, Kimi Code, WorkBuddy, Gemini CLI, GitHub Copilot CLI, VS Code, Windsurf, Devin, Kiro, Factory Droid, Junie) and gives each a switch. It keeps a copy of a client's settings before it changes them, and touches only its own entry.
- **Asks several engines at once.** There are 31 to choose from. A page two of them found is passed on once, and so is the same text under another address.
- **Goes on when one fails.** One that is rate limited, too slow or finds nothing gives its place to another.
- **Shows what each engine gave**, what several of them found, and what the AI gets of it.
- **Says what a mix is worth.** For the engines we measured, it shows the score of each alone and of any mix of them.

![A search: what each engine found, side by side](docs/result.png)

## Three ways to mix

| | Who is asked | Results for the AI, unless you say otherwise |
| --- | --- | --- |
| 中英互补, the usual one | Keenable and Parallel, the best on our Chinese and our English questions | up to 6 |
| 找得更全 | the same two, and a third if you add its key | up to 10 |
| 自己搭配 | two to four that you pick | up to 10 |

You can have 6, 10 or 20 instead. An AI can also ask for more itself.

## Why more than one

A small test: 80 questions with a known answer, 34 in Chinese and 46 in English, six results each. The score is how much of what there was to find was found.

| Asked | Chinese | English | All |
| --- | --- | --- | --- |
| **Keenable and Parallel, 6 results in all** | 95 | 100 | **98** |
| Parallel | 91 | 95 | 93 |
| Keenable | 92 | 93 | 93 |
| You.com | 88 | 93 | 90 |
| Tavily | 81 | 89 | 86 |
| DeepSeek | 86 | 73 | 79 |

Measured in October and December 2026. The other engines haven't been measured, and the app gives them no score.

## Install

1. Download the dmg from [Releases](https://github.com/mdwsk88/mixed-search/releases), open it, and drag the app into Applications.
2. The first time, open it from the Applications folder: the app list of macOS 26 shows it only after that. Apple hasn't checked the app, so macOS stops it. Open System Settings › Privacy & Security, scroll down, and click Open Anyway.
3. Click 全部接入 to connect every client, or 自己选 to choose. New sessions have the search; Claude Desktop needs a restart.

Connecting Claude Code or Codex also turns off its own web search, so that this one is used. 恢复 turns it back on, and so does disconnecting.

## Good to know

- **Privacy.** What you search for goes to the engines in use, and to the one that stands in when one fails. Keys stay on your computer, in a file only you can read (`~/Library/Application Support/MixedSearch/keys.json`).
- **How far it is tested.** Claude Code and Claude Desktop have been used with it for real. The other clients' settings are written the way each one documents. The engines that need a key have been checked against recorded replies, not with real keys.
- **It is small.** Every AI session starts its own copy of the search program: 6 MB of memory, and 6 ms to its first answer.
- **To remove it**, click 全部断开 first, which also brings the clients' own search back. Then delete the app and `~/Library/Application Support/MixedSearch`.

## Build it

With [Rust](https://rustup.rs) (1.101 was used) and Xcode's command line tools:

```bash
cargo test --workspace
scripts/bundle.sh   # makes dist/混合搜索.app
```

`crates/core` has the engines, the mixing and the clients' settings; `crates/mcp` is the MCP server the clients start; `app` is the window, made with Tauri.

## License

MIT. How the engines are asked was ported from magpie-search-mix and magpie: see [NOTICE.md](NOTICE.md). The licences of the packages in the app are in its `Contents/Resources/LICENSES.txt`.
