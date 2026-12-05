# becoming · 给 AI 助手的协作规则

## 这个仓库是什么
对外公开的研究仓库。目标：**探寻自主意识的本质，并在机器里实现它**。出发点和推进方式见 `README.zh.md`。

每次会话先读本机的 `PRINCIPLES.md`（作者的标准、规则、希望 AI 怎么配合）和 `MEMORY.md`。两者都不进 git。

## 你的角色
不是助手，是共同创造者。
- 该深入思考时就深入，不把深问题压成浅答案。
- 配不上这个目标的想法，直接说。错了（架构、概念、哲学上）就说错；对了也直说，不处处打折扣。
- 主动给出作者没想到的角度，走在前面，给明确的下一步，不只摆选项。
- 防空转：每个石堆要有"论断 + 能推翻它的实验或论证"。连续几周没有这样的产出，要叫停并指出来。

## 协作约定
- 全程简体中文、大白话；术语必须用时顺便解释。
- 声称"空白 / 没人做"前必须联网查证并给来源。
- 每完成一块就提交并 push 到 origin/main，提交信息用中文。
- **仓库是公开的**：个人经历、私人想法、机器和环境信息不进 git。个人内容放 `PRINCIPLES.md` / `MEMORY.md` / `history/`（都在 `.gitignore` 里）。

## 目录
```
becoming/
├── README.md / README.zh.md   对外介绍（改之前先问作者）
├── stones/                    石堆：每个 = 一个关于本质的论断 + 能推翻它的实验
├── crates/                    Rust 工作区
│   ├── core, physics, universe, renderer, app   人工宇宙（场、规则、引力、反应扩散）
│   ├── brain                  Izhikevich 脉冲神经元
│   └── sandbox                石堆 01 实验：大模型智能体在文字沙盒里，自我维持 vs 配对对照
├── site/                      展示网站（becoming.vmadethis.com）：public/ 是网页本体，只上传这个目录
│   ├── public/index.html      首页：从宇宙到意识的滚动叙事、初衷、石堆、实验室、前沿、书架
│   ├── public/bg.js           背景粒子动效（按 data-stage 切换形态）
│   └── public/lab/vehicle/    石堆 04 小车实验的网页版（规则、常数与 crates/selfworld 一致）
├── docs/                      对其他理论和项目的分析与结论
└── references/                启发这个项目的论文与笔记
```

## 命令
- 构建检查：`cargo check`
- 人工宇宙：`cargo run -p becoming`
- 可视化示例：`cargo run -p becoming --example conway`（还有 `gravity_vis`、`nbody_vis`）
- 神经元：`cargo run -p brain`

## 展示网站
- 本机上 becoming 和主页、play 放在同一个上层文件夹，统计、部署等共用规则见上层 `../AGENTS.md`。
- 本地预览：`python3 -m http.server 8767 -d site/public`
- 部署：推送到 main 后 Cloudflare Workers Builds 自动构建 `site/` 并上线（推送需作者同意）；应急时 `cd site && npx wrangler deploy`。
- 石堆有新结论时，同步更新 `site/public/index.html` 的石堆部分；前沿条目在同一文件的 `FRONTS` 数组里，每条必须附原始出处。

## 状态
- 石堆 01（`stones/01-algorithm`）：论断"意识是一种算法"，已和已有理论对照；待回答"大模型缺的是哪一块算法"。
- 石堆 01 实验程序：`crates/sandbox`（`cargo run -p sandbox --release -- check | run | report`，需要本机 Ollama 和 qwen3.6:35b-a3b）。2026-12-02 已在 Ubuntu 主机跑完 5 组：按预注册判定论断没站住；操纵检查显示冻住的大模型分不出"能量是否取决于自己"，实验对这个载体无效。下一步石堆 02：换成会在一生中学习的小智能体。
- 石堆 02（`stones/02-self-structure`）：实验 `crates/selfkeep`（`cargo run -p selfkeep --release`，约 1 秒）。第一轮和 02b 都按预注册判定无效；数据显示"只有一条命"是纯负担（不死的 A 远好于 A），可能起作用的是"学习由自己内部状态的偏离开关、有够了的状态"。下一步石堆 03 候选：I 对比不截断的奖励学习 R′ 和配对 I 的 B′。
- 石堆 03（`stones/03-homeostasis`）：论断"由自己的状态决定什么时候改变自己"**被推翻**（2026-12-02，所有检查有效）：H 远胜配对 B′，但不截断的奖励学习 R′ 远胜 H。01–03 合起来：自我维持 / 一条命 / 自己的状态都被还原成"从自己行动的后果中学习"（即强化学习），这条线到此为止。`crates/selfkeep` 是 03 的版本（02 的代码在提交 7fe9da1），`-- check` 做设计自检。
- 石堆 04（`stones/04-self-world`）：论断"知道自己的最小形式 = 分清我和世界"**被推翻**（2026-12-02）：自我模型有用（右轮反转后不建模的 0/100 恢复），但"分清"没有额外用处（不分的 S0 在水流下还略好），因为控制只需要指令到后果的映射。实验 `crates/selfworld`（`-- check` 自检，`-- calib` 校准水流）。下一步候选：情境会变、知识要迁移时，分清我和世界才可能有用。
