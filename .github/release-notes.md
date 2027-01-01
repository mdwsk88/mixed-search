# Mixed Search 0.3.1

这一版撤下了 Keenable 和 Tavily 的评测分数：两家的条款限制公布 benchmark 结果，应用、README 和评测包里都不再展示，只保留 Parallel、You.com、DeepSeek 的分数。默认组合仍是 Keenable + Parallel，都不用密钥，界面上 Keenable 显示「暂无分数」。

同时公开了评测包 `bench/`：80 题（中文 34、英文 46）、逐题判分和复算脚本，分数换算为 round(100 × 得分 / 147)。Parallel + You.com 96 分，单独 Parallel 93 分，只多对 4 题，只能说有希望、不算证明。

安装：下载 dmg，拖到「应用程序」，第一次从「应用程序」里打开。应用未经 Apple 公证，macOS 会拦下，需要在系统设置 › 隐私与安全性里点「仍要打开」。仅支持 Apple 芯片，macOS 13+。搜索词会发给正在使用的搜索服务，包括顶替的那一家。
