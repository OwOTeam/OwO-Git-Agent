---
name: owo-git-agent
description: >-
  Develop, repair, test, merge and release OwO! Git Agent, this repository. Use for every task here, before writing
  code or a plan: new features, bug fixes, UI feedback on the glass or classic interface (太挤、换行、没有设计、颜色不对),
  tests, CI, cleaning build caches and work trees (硬盘不够、清理缓存、删工作树), working beside other conversations,
  合并到 main、推送、发版、打 tag, even if the user only says 继续 or 加个小功能. Says which other skills to load,
  which colours and components to use, how to save disk space, and when remote CI may run.
  Not for other projects, nor for questions about Git that do not touch this code.
---

# OwO! Git Agent 的开发流程

> **先加载 `owner-profile` 技能**：怎么沟通、什么时候能动手、怎么收尾。这里只写本项目特有的做法。

目标：不管开几个对话，做出来的东西流程一样、样子一样，并且少占硬盘、少跑远程 CI。

规则的出处只有一个，这里只指路，不抄：

| 想知道 | 看 |
| --- | --- |
| 目录、命令、踩过的坑、改了什么要检查什么 | [CLAUDE.md](../../../CLAUDE.md) |
| 每个功能怎么设计、界面规则 | [docs/DESIGN.md](../../../docs/DESIGN.md)，界面在第 7 节 |
| 为什么这样取舍 | `docs/adr/` |
| 正在做和没做完的事 | `docs/TODO.md` 和 `docs/plans/` 里没打勾的条目 |
| 当 PM：接需求、派活（subagent、子对话、Codex、Antigravity）、核对、交接 | [docs/pm.md](docs/pm.md) |

## 接到任务

1. **看有没有别的对话在做**：`git worktree list`、`git status`、`docs/plans/`。别人没提交的文件不碰。两个以上对话同时工作时，先读 [sessions.md](docs/sessions.md)。
2. **看硬盘**：`python3 scripts/caches.py`。剩余不到 30 GB 就不新建工作树，排队做，或者先清理。
3. **加载技能**：一律加 `software-engineering`。只改玻璃界面加 `clear-glass-ui`；只改经典界面加 `ui-ux-design` 和 `owo-frontend-ui-release`；两套都改就都加载，但每套只按自己的规范改。改 AI 接入再加 `claude-api`。
4. **新功能先查一遍有没有现成的**：`docs/DESIGN.md` 第 3 节的需求表列出了每个功能在哪些文件。
5. 新功能先给编号的方案，同意后再写；指明了位置的小问题直接改。

## 动手

顺序固定，后一步依赖前一步：

1. `domain` 写规则和单元测试，`engine` 写用例和集成测试，`app` 只翻译成接口。
2. 接口有变：`docs/api/openapi.json`、`docs/API.md`、`web/src/api/types.ts` 一起改。
3. 行为写进 `web/src/logic`，共用的面板写进 `web/src/features`。
4. **两套界面都接上**，再写浏览器测试。测试会对两套各跑一遍。
5. 三种语言的文案，写法见 [interface.md](docs/interface.md#文案)。
6. 右键菜单、使用说明（`board_help.*`）、首次引导（`tour.*`）里受影响的地方一起改。
7. 智能体能看到或用到的东西变了（看板标记、工具、预演），同时改给使用者的技能包 `skills/work-with-owo-git-agent`。
8. 需求表加一行，再按 `CLAUDE.md` 的“改了什么就检查什么”更新文档。

界面上的事，动手前读 [interface.md](docs/interface.md)：颜色按含义选，部件先用现成的。

## 所有者定下的产品规则

新功能也要遵守，不必再问：

- **先演练，同意后才执行。** 会改动仓库的操作，先说明会变成什么样，再动手。智能体和 AI 提议的操作也一样。
- **会丢东西的操作**：确认框默认停在“取消”，写明什么会保留，并给出撤销或备份。从列表移除项目不删硬盘上的文件。
- **做不了的操作不给按**：没有改动就不能储藏，分支在同一个提交上就不显示合并。
- **读对话、联网、上传之前先问。** 看板读取对话的来源开关对所有项目生效。智能体互看正文和互问另按项目许可：首次默认弹窗，项目单独设置优先，按量或计费不明的提问逐次确认（设计文档 5.142）。
- **花钱的事写清楚**：云端模型每次都记用量和费用。查不到的写“未知”，不写 0。
- **显示不了就说原因**：写出大小、类型或怎么处理，不留空白，也不反复刷新。
- **看板的标记只用英文**，例如 `[WIP]`、`[done]`、`[TODO]`，和对话标题的写法一致。
- **三个系统、三种语言、两套界面**都要能用。只有一处能用的，算没做完。安装包先只有 Windows 和 Linux 的，macOS 只保证能编译。

## 测试

本机先测够，远程只做本机做不到的事。先静态后动态：每次构建要写几 GB，不要靠反复构建找错误。中间的提交只要求静态检查通过。

| 时候 | 跑什么 |
| --- | --- |
| 写的过程中 | 只做静态检查，攒几处一起跑：`cargo check --workspace --tests`、`npm --prefix web run typecheck`、`scripts/check_*.py` |
| 一批改动全部做完 | `scripts/check.sh --quick` 一次。没过的先全部读完、一起改好，再只跑那几项：`cargo test -p owo-git-engine --test <名字>`、`npm --prefix web run e2e -- e2e/<文件>.spec.ts --project glass` |
| 合并到 main 前 | `scripts/check.sh` 一次，跑完再改了代码就重跑受影响的部分 |
| 推送后 | 远程 CI，只为 Windows 和干净的环境；macOS 手动才跑 |

改过界面就截图自己看：两套、深浅各一次，宽度取 860、1360。1.0.0 之后先不测、也不验收手机宽度（所有者 2026-12-26 定的，第一批用户用 Windows 和 Linux 电脑）：布局照旧要能变窄，但不为它写新测试，也不花时间截图。

## 收尾

- 提交：按路径暂存，英文 Conventional Commits，不带 AI 署名。只提交自己的文件。
- 交代：已提交、已合并、已推送、已安装分开说；没验证的写出来。
- 清理：`python3 scripts/caches.py --trim`；分支合并后按 [sessions.md](docs/sessions.md#合并和清理) 删掉工作树。
- 推送、打标签、发布见 [release.md](docs/release.md)。**没有明确说推送，就不推送。**

## 怎么更新

所有者纠正了某种做法，以后还会遇到：流程和界面写在这里，代码里的坑写进 `CLAUDE.md`，功能的规则写进 `docs/DESIGN.md`。对所有项目都适用的，改 `owner-profile`。
