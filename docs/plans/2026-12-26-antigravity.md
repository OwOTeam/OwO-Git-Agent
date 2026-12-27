# 接上 Google Antigravity（分析和方案）

状态：2026-12-26 写好，所有者同意[第 5 节](#5-要你定的)的六处都按推荐（A）。2026-12-27 所有者已经登录 `agy`，让这件事**提前做**，不等 v1.2，并允许用 Helium 的额度试真程序和派活。第 1、2 步已经开工。1.0.0 不等它：赶得上统一验收的步骤一起进，赶不上的随后面的版本。
依据：本仓库的代码和设计文档；Antigravity 的官方文档、更新记录和条款，都是 2026-12-26 读的。论坛和博客只当线索，用到时会写明。官方没写、也没试过的，一律写“未知”。
号码（FR、设计文档的小节、ADR、错误码）动工时再取。

## 1. 结论

1. **大部分都能接上**：派任务、批准、停止、接着说、选模型、看额度、工具、技能、看它现在在做什么，官方都给了入口；条款也写明允许别的程序这样启动它。
2. **做不到的有两件**：用它的登录给“问 AI”提供模型（条款禁止）；从钩子看出它“正在等你允许”（没有这种事件）。
3. **还不清楚的，要用真程序试**：我们的 `git` 替身在它的沙盒（和电脑隔开的环境）里还在不在、对话记录里每一行怎么写、没信任过的项目里它会不会先运行项目自带的程序。

### Antigravity 现在是什么

| | 说明 |
| --- | --- |
| 有哪几种 | 桌面版（App）、命令行版（`agy`）、独立的编辑器（IDE）、各编辑器的插件、Python 工具包（SDK） |
| 版本 | 命令行 1.6.4，2026-12-24（[发布页][releases]）；桌面版 2.43.1，2026-12-24（[更新记录][changelog]） |
| 系统 | Linux、Windows、macOS，x64 和 ARM64 都有 |
| 和 Gemini CLI | Gemini CLI 的接班人。从 2026-06-18 起，个人账号不能再用 Gemini CLI，只剩公司许可和付费的 API 密钥（[公告][gcli]、[停用说明][gcli-end]）。所以 **Gemini CLI 不是更好的门** |
| 变得多快 | 命令行从 12 月 10 日到 24 日出了 10 个版本（1.5.28 到 1.6.4） |

本程序用得上的是**命令行版**。只装桌面版时，能接的只有技能、工具和钩子，因为这三样两边读同一处文件；派任务和查额度要有 `agy`。桌面版会不会附带 `agy`，文档没写。

### 三扇门，选哪扇

| 门 | 是什么 | 够不够用 |
| --- | --- | --- |
| **`agy acp`** | ACP 是编辑器和智能体之间的公开协议，用标准输入输出传 JSON。Zed、JetBrains 就这样接它（[ACP][acp]） | **够**：过程、批准、取消、恢复、模型、模式都有 |
| `agy -p` | 一问一答，输出 JSON（[无界面模式][headless]） | 不够：**不能问你**，要批准的一律拒绝；发批准的消息会直接结束 |
| Python SDK | 自己写智能体用 | 不合适：要 API 密钥、Google Cloud 或本机模型，用不了订阅（[登录][auth]） |

ADR-0023 当时没选 ACP，写的是“以后要支持别的智能体时再考虑”，现在正是这种情况。

## 2. 逐项对照

“现在”两列的依据是设计文档，括号里是小节。来源那一列都是 2026-12-26 读的。

| 接法 | Claude Code | Codex | Antigravity | 来源 |
| --- | --- | --- | --- | --- |
| 派任务、看过程（5.39） | `claude -p` 的 JSON 流 | `codex app-server` | **能**：`agy acp` | [ACP][acp] |
| 批准（5.39） | 通过我们的 `approve` 工具问 | 在自己的连接里问 | **能**：在连接里问。你在它设置里“总是允许”的不会再问 | [ACP][acp] |
| 它反过来提问 | 没有专门处理 | 没有接 | **部分**：我们不声明会显示表单时，它把问题写成文字，你用“接着说”回答 | [ACP][acp] |
| 停止、接着说（5.39） | 发中断，不停就结束进程；`--resume` | `turn/interrupt`；`thread/resume` | **能**：`session/cancel`、`session/resume`，比 Claude Code 的正式 | [ACP][acp] |
| 权限模式（ADR-0023） | 四种 | 四种 | **部分**：见[第 5 步](#第-5-步高派任务给它)的表 | [模式][modes] |
| 预演 Git（5.43） | `PATH` 最前面放我们的 `bin/git` | 同左；沙盒里不执行，到外面再问 | **未知**：没开沙盒时应该行；沙盒里没挂载的路径看不见，替身可能不在 | [沙盒][sandbox] |
| 不许推送（5.39） | 用环境变量让 Git 拒绝 | 同左 | **多半能**：更新记录提到命令会继承环境变量，没有专门的说明。要试 | [更新记录][cli-log] 1.5.28 |
| 模型和档位（5.101） | `initialize` 给列表 | `model/list` | **能**：ACP 的 `model` 和 `thought_level`，也有 `agy models` | [ACP][acp] |
| 每一轮的用量（5.42） | 结果里有 | 累计数 | **部分**：一轮结束时给 token 总数。细分字段、是套餐还是 credits 付的，未知，照规矩记“未知” | [更新记录][cli-log] 1.5.15 |
| 额度（5.42、5.96） | `/usage` | `account/rateLimits/read` | **能**：`agy usage --json`。分 Gemini 一组、Claude 和 GPT 一组，各有 5 小时和每周。用 API 密钥登录时没有 | [额度][usage] |
| 登录了没有 | `claude auth status` | `account/read` | **能**：`agy login --status` 会打印邮箱，本程序不调用。套餐名称从 `agy acp` 的会话元数据读取 | [登录][auth] |
| 读对话（5.14、5.61、5.93） | 读 JSONL，格式没公开 | 同左 | **部分**：`transcript.jsonl` 放在哪是公开的，每一行怎么写没公开；主要的存储是 SQLite 数据库，格式也没公开 | [钩子][hooks] |
| 删除对话（5.56） | 我们自己删文件 | 同左 | **能**：`agy conversations clean <编号>`，有 `--dry-run`，开着的它自己会跳过。桌面版的对话能不能这样删，未知 | [对话][conversations] |
| 钩子：现在在做什么（5.104） | 12 种事件 | 9 种，要你确认一次 | **部分**：有开始、工具前后、一轮结束（被打断也算）。**没有“在等允许”** | [钩子][hooks] |
| 我们的工具（5.41、5.74、5.77） | `claude mcp add-json` | `codex mcp add`，再改一行 | **能**：`~/.gemini/config/mcp_config.json`，桌面版和命令行共用。默认每次调用最多 3 分钟，能改 | [MCP][mcp] |
| 技能开关（5.11） | 全局和项目 | 只有全局 | **能**：`skills.json` 的 `exclude`，全局和项目都有。只能关，不能单独开 | [自定义的位置][discovery] |
| 技能包（5.49） | 链接放 `.claude/skills` | 链接放 `.agents/skills` | **多半现在就能**：它也读 `.agents/skills`。项目里的链接指向项目外面，读的时候会不会多问一次，未知 | [技能][skills] |
| 工位的形象（5.93） | 说话的气泡 | 坐在箱子里的人 | **能**，自己画，不用它的标志 | |
| 排队时认出是谁（5.88） | 看环境变量 | 同左 | **未知**：没找到它给命令加的记号。认不出就写“终端” | |
| “问 AI”用它的账号（5.46） | 没有 | ChatGPT 登录 | **不能**：条款禁止把它当成单纯的模型来用。Google 另有一个试点，只给名单上的 7 个程序，没写怎么申请 | [条款][terms]、[试点][pilot] |

## 3. 条款怎么说

[条款][terms]和[常见问题][faq]说的一样：

- **允许**：不改动它，通过它支持的接口使用。条款点名了 ACP、无界面模式、MCP、技能和钩子。Google 自己也举了例子：T3 Code 用的就是官方的 Antigravity（[试点][pilot]）。
- **不允许**：把它的登录凭据拿到别的程序里用；改动或绕过它；把它当成单纯的模型接口；几个人共用一个账号。违反会停用 Antigravity，能申诉，不影响别的 Google 服务。

所以本程序只启动用户自己装的 `agy`，不碰登录信息，没登录时打开终端运行 `agy login`。和现在对 Claude Code、Codex 的做法一样。

## 4. 步骤

每一步单独也有用。顺序：先做一定行的，再试真程序，最后做大的。

### 第 1 步（高）：技能页认得 Antigravity

- [x] 已完成（2026-12-27）：`skills/agents.rs` 按各自独有的文件或文件夹区分 Gemini CLI 与 Antigravity，技能开关写入 `~/.gemini/config/skills.json` 与 `.agents/skills.json` 的顶层 `exclude`，界面按项目时提醒 `.agents/skills.json` 会进 Git，通用技能包装给全部项目时共用 `~/.agents/skills` 里的链接；只装给一个项目时它看不到（第 2 步的问题 9）。用真的 `agy` 1.6.4 核对过：项目里 `.agents/skills.json` 的 `exclude` 关得掉技能。

**最小，一定做得成**，只读写官方写明的文件。

- **现在**：只装了 Antigravity 的电脑上，技能页写着“Gemini CLI”，因为两家都用 `~/.gemini` 文件夹。在那里关掉一个技能，写的是 `~/.gemini/settings.json`，Antigravity 的文档里没有说会读它。
- **改完**：有单独的一项“Antigravity”，关掉就写进它自己的 `~/.gemini/config/skills.json`。没有装 Gemini CLI，就不列出来。
- **代价**：`skills/agents.rs` 加一行，“装没装”从只看一个文件夹改成能看几处，再加测试、5.11 的表和 README。不联网，不启动它，不花额度。
- **要说明的**：按项目关时写的是 `.agents/skills.json`，它会进 Git，别人也会受影响。只放在命令行版自己文件夹里的技能，这个办法关不掉。
- **真程序**：不需要。做完想核对，`agy -p "/skills"` 不花额度。

### 第 2 步（高）：用真程序试一轮，只记事实

- [x] 2026-12-27 做完：`agy` 1.6.4，Linux，12 个短对话。**问题 1 和 2 在不开沙盒时都通过，可以派任务；第一版不给“自动”。**

| 问题 | 答案 | 所以 |
| --- | --- | --- |
| 1 替身 | 不开沙盒：用的是替身，也连得上服务。沙盒里：`PATH` 照传，但看不见数据文件夹，也连不上服务 | 派任务用 `default`，不带 `--sandbox` |
| 1 自动模式 | 沙盒里不问就能改项目文件、执行 `git clean -fd`；提交和推送会到沙盒外面做，也不问 | 不给“自动” |
| 2 禁止推送 | 沙盒内外都失败（128），远程没有变 | 现有做法照用 |
| 3 没信任的项目 | 第一次提问时，项目自带的钩子和 MCP 服务器**不问就启动**；新建对话时还没有 | 启动前自己先查 `.agents`，列出来问用户 |
| 4 不答批准 | 等了 630 秒还在等，之后同意照常执行 | 不用另外保活 |
| 5 用量 | 有输入（不含缓存）、输出（含思考）、读写缓存、思考和总数。分不出套餐、credits 和密钥，不含子代理的 | 谁付钱记“未知”，子代理另算 |
| 6 MCP 的文件夹 | 项目自带的和 ACP 传入的，都在对话的项目文件夹里启动。标了只读的工具仍然每次都问 | 派任务时由我们自动回答自己的只读工具 |
| 7 钩子 | 什么都不输出和输出 `{}` 都照常往下走。它等钩子做完，每一步多 0.05 到 0.1 秒 | 我们的命令不用改，但要快 |
| 8 对话记录 | 每行有编号、来源、类型、状态、时间和内容，**没有项目文件夹**。后台命令先是 `RUNNING`，做完另有一条；子代理有自己的文件夹 | 文件夹从 `session/list` 取 |
| 9 技能链接 | 项目里指向外面的链接**不列出，也不提示**；全局 `~/.agents/skills` 里的会列出，读的时候要问 | 按项目装的技能包它看不到，要另想办法 |

写第 5 步之前还要知道：

- 它自己每一轮都先运行几条 Git 命令，也经过替身。所以“见到过替身”证明不了**它替用户运行的命令**也经过替身，沙盒里就是反例。
- 恢复对话后，模型、档位和模式都回到默认，每次都要重新设。
- 命令失败时状态仍是 `completed`，要看 `exit_code`。文件夹不存在时 `session/new` 照样接受，要自己先查。
- 它给命令设了 `ANTIGRAVITY_AGENT` 和 `ANTIGRAVITY_CONVERSATION_ID`，排队时认得出是它。
- 没登录时，`login --status`、`models` 和 `usage` 都以 1 结束，ACP 回答 `-32000`。已登录时 `login --status` 会打印邮箱，不能进日志。

仍然不知道的：全局 MCP 设置的文件夹；`plan` 和 `accept-edits` 实际能改什么；用 credits 或密钥时的用量；Windows。

- **现在**：上面的“未知”只能猜，猜错了，后面几步要重做。
- **改完**：这份方案里多一张表，写着每个问题的答案、版本和日期。
- **代价**：要所有者先装好 `agy` 并登录，**需要同意**。都在 `/tmp` 里的空仓库里试。分两批：
  - **不花额度的**：版本、登录状态、模型列表、`agy usage --json` 有哪些字段、`agy acp` 打招呼、新建对话时给什么。
  - **花额度的**：约 10 个很短的对话，用便宜的模型。官方例子里，一句话的提问就读了 1 万到 3 万 token，所以一共大约 10 万到 30 万。

| 要弄清的 | 哪一步要用 |
| --- | --- |
| 1. 它运行 `git status` 时，用的是不是我们的替身？开了沙盒呢？ | 5 |
| 2. 禁止推送的环境变量，传不传得到它的命令里？ | 5 |
| 3. 项目里有 `.agents/hooks.json` 或 `mcp_config.json`，从来没信任过，`agy acp` 会不会直接运行？ | 5 |
| 4. 一个批准放着 10 分钟不答，它还等不等？ | 5 |
| 5. 一轮结束时的用量有哪些字段？分不分得出套餐、credits、密钥？ | 4、5 |
| 6. 它启动 MCP 服务器时，在哪个文件夹？桌面版开着两个项目时呢？ | 3 |
| 7. 钩子什么都不输出、只输出 `{}`，各会怎样？每一步慢多少？ | 6 |
| 8. `transcript.jsonl` 每一行有什么？写着项目的文件夹吗？有没有后台命令和子代理？ | 7 |
| 9. 项目里指向外面的技能链接，读的时候问不问？ | 1 |

### 第 3 步（高）：把我们的工具接给它

- [x] 已完成（2026-12-27，FR-180）：`workspace/connect.rs` 拆成 `connect/{claude,codex,antigravity}.rs`，用独立类型 `ToolAgent`（不改 `domain::board::Agent`）；直接改写 `~/.gemini/config/mcp_config.json` 中 `mcpServers.owo-git-agent` 一条（`timeoutSeconds: 1800`），不启动 `agy`，其他内容一字不动、读不懂不写；“设置 → MCP”最上面新增“本程序自己的服务”，并修正按项目装技能包时对 Antigravity 的说明。**尚未验证**：全局设置（`~/.gemini/config/mcp_config.json`）里的服务在哪个文件夹启动。它报的名字是 `antigravity-client`，已写进 `domain/visits.rs`，等用户同意的时间按它设置里的时限算。

- **现在**：在 Antigravity 里说“看看看板上还有什么没做”，它看不到看板。它要提交，就直接提交了。
- **改完**：在“设置 → AI 服务”点“接上”，桌面版和命令行版都能读看板、历史和 CI；想推送时可以先申请，你在本程序里看过预演再同意（5.77）。它自己直接运行 `git`，这里仍然管不到，和另外两家一样。
- **代价**：`workspace/connect.rs` 加一种写法，技能包的说明加上它的名字。**建议由我们写那一个条目**，不用 `agy mcp add`：只装桌面版时可能没有 `agy`，它又不能设时限，还会去掉文件里的注释。这和 5.76 “不直接改它们的文件”不同，所以照钩子的做法：别的内容一字不动，读不懂就不写。时限写 30 分钟，和 Claude Code 一样。
- **要说明的**：它默认每次用工具都问你。想少问，可以在它的设置里放行 `mcp(owo-git-agent/*)`；申请 Git 操作仍然要在本程序里同意。
- **真程序**：问题 6。文件夹不对时，我们的工具认不出是哪个项目，会拒绝。那就改成每个项目各放一份 `.agents/mcp_config.json`，写明文件夹，并且不进 Git。

### 第 4 步（中）：显示额度，同时让程序能有第三个智能体

- [x] “显示额度”已完成（2026-12-27）：`engine/src/agents/antigravity.rs` 只读运行 `agy usage --json`（不运行会打印邮箱的 `agy login --status`）；`ToolAgent` 改为共用的 `workspace/programs.rs` 的 `Program`（不改会落盘的 `domain::board::Agent`），用于连接工具和订阅额度；设置、额度那一行和 `quotas` 都已接上 Antigravity，组名按原文显示，支持提醒线和 5 小时/每周预留（不含模型和档位）。**尚未完成**：“收成一张表”（把任务、看板、对话、工位里写死的两个智能体统一收拢）还没做；未登录时 `agy usage --json` 的退出码 1 与其它错误暂统一报 `agent_failed` 并保留旧读数，待真程序未登录态核对。

- **现在**：额度那一行只有 Claude Code 和 Codex。Antigravity 用到哪了，要打开它才知道。
- **改完**：多一行，例如“Antigravity：Gemini 模型，5 小时内还剩 94%，本周还剩 60%”，快用完时照样提醒。
- **代价**：查询本身很小。大的是**现在到处写死了两个智能体**：Rust 里约 30 个文件、100 处，页面 19 个文件（见[附录](#附录现在哪里写死了两个)）。先单独提交一次，把它们收成一张表，界面上什么都不变，再加第三个。第 5 到 7 步都要用，谁先做谁带上。
- **真程序**：问题 5 的不花额度部分。

### 第 5 步（高）：派任务给它

- **现在**：新建任务只能选 Codex 或 Claude Code。
- **改完**：能选 Antigravity，例如派“把登录按钮改成蓝色”。过程、批准、停止、接着说、任务后的检查、采用和撤回都和现在一样；它要 `git commit` 时，先看到预演。
- **代价**：最大的一步。`crates/engine/src/agents` 里加一个模块，把 ACP 翻译成现有的 `Order` 和 `Event`；大小可以参考 Codex 那一套，现在是 1,163 行。另外要一个假的 `agy` 给测试用。最低版本定 1.6.1，更早的在换了文件夹接着说时，会在旧文件夹里运行命令。
- **真程序**：问题 1 到 5。**1 和 2 没有通过，就不做这一步**：不能派一个绕过预演、又能推送的任务。

| 我们的模式 | 用它的哪个 | 差别 |
| --- | --- | --- |
| 计划 | `plan`，所有批准都拒绝 | 官方只说它会“先计划”，没说改不了文件。你设过“总是允许”的仍会执行，所以要写明不是锁 |
| 手动 | `default` | 一样 |
| 自动 | 第一版先不给 | 会在沙盒里运行命令；它认为安全的修改，**不问就能写进别的仓库**，我们的快照和撤回管不到那里 |
| 全部放行 | `--dangerously-skip-permissions` | 一样 |

可以多给一个“改文件不问，命令要问”（`accept-edits`），填补“自动”的空缺。

### 第 6 步（中）：跟随，马上知道它在做什么

- **现在**：你在 Antigravity 里干活，工位上没有它。
- **改完**：工位上多一个座位，写着“正在改 `login.ts` · 实时”。桌面版和命令行版都算，因为读同一个钩子文件。一个项目一个开关，默认关，和现在一样。
- **代价**：`~/.gemini/config/hooks.json` 里加一个以我们命名的条目。它的格式是“名字 → 事件”，去掉时不会碰到别人的。
- **看不到的**：没有“在等你允许”的事件，所以只能写“已经 3 分钟没有动静，也许在等你允许”。
- **最低版本 1.5.30，更早的不写**：1.5.25 之前钩子一出错，它的每个工具都会被拦住；1.5.30 之前，回答 `{}` 也会被当成拒绝（[更新记录][cli-log]）。
- **真程序**：问题 7。我们的命令现在什么都不输出，而它要求输出 JSON。它会等钩子做完（[插件][plugins]一页写明是同步的），所以还要量每一步慢多少。Windows 上另外试，之前先不支持。

### 第 7 步（中）：读它的对话，放进看板和工位

- **现在**：看板只从 Claude Code 和 Codex 的对话里找没做完的事。
- **改完**：在 Antigravity 里说过“这个以后再修”，看板上也会出现一张卡片，点开能看对话，也能用 `agy --conversation <编号>` 接着说。
- **代价**：写一个新的读取器，加一个单独的许可（“允许读取 Antigravity 的对话”）。删除改用官方的 `agy conversations clean`，先 `--dry-run` 给你看清单，要补一条 ADR，因为它会把子代理的对话一起删掉。
- **真程序**：问题 8。命令行版的对话属于哪个文件夹，能用 ACP 的 `session/list` 查到；桌面版的查不到，得看记录里写没写。

### 第 8 步（低）：补齐

- **形象**：现在工位上只会画两种。改完有第三种，自己画，先给你看小样。
- **自动模式**：问题 1 证明沙盒里也看得到替身以后再加。
- **Windows 上的钩子**：试过再打开。

## 5. 要你定的

已经定了的（所有者 2026-12-26）：

- **对话的格式自己分析**：开通会员后，所有者专门和它聊几段给我们分析。只看这几段，不看别的对话；照着写一个读取器，看不懂的行跳过，因为格式没公开，以后可能会变。这就是下面第 6 条的 A。
- **以后还要接别的智能体**：第 4 步的那张表按“随时能再加一个”来设计，不只是把两个改成三个。加一个新的，应该只写一个自己的模块、在表里加一行，其他地方不用找。第 7 节第 1 条（ACP 写成通用的）因此一起做。
- **`agy` 已经装好**：命令行版 1.6.4，用官方脚本装在当前用户下，不要管理员权限。桌面版不带它。登录由所有者自己做。

其余几处，所有者 2026-12-26 同意都按推荐做：

1. **走哪扇门？** 推荐 A。
   - A. `agy acp`。例如它要运行 `rm`，会停下来问你。代价：要多写一个协议的翻译。以后别的支持 ACP 的智能体，大部分也能照用。
   - B. `agy -p`。代码少一些，但问不了你：它要运行 `rm`，只会被自动拒绝，然后接着做别的。
   - C. Gemini CLI。个人账号从 6 月 18 日起用不了，只适合有 API 密钥的人。
2. **能不能用你的账号试？** 推荐 A。
   - A. 先跑不花额度的命令，把结果给你看；再做约 10 个短对话，大约 10 万到 30 万 token。
   - B. 只跑不花额度的。第 3 步能写完但没试过，第 5 到 7 步的关键问题仍是未知。
   - C. 都不试。只能做第 1 步。
3. **先做到哪？** 推荐 A。
   - A. 第 1 步先做；第 2 步试完，你看过结果，再定后面几步。
   - B. 直接定到第 5 步。例如问题 1 没通过，写好的翻译就用不上。
4. **第一版给不给“自动”？** 推荐 A。
   - A. 不给，换成“改文件不问，命令要问”。例如它跑测试前会问你一次。
   - B. 给。省几次点击；但它可能不经过预演就改 Git，也可能改到别的仓库。
5. **1.0.0 要不要为它先改？** 推荐 A。这件事只有 1.0.0 公开之前能选。
   - A. 不改。1.0.0 遇到不认识的智能体，会整个看板打不开，所以以后把 Antigravity 的任务、卡片和许可存进新的文件。例如更新失败、退回 1.0.0 时，暂时看不到 Antigravity 的任务，更新后又出现。这是 ADR-0059 已有的做法。
   - B. 现在就让 1.0.0 认得“别的智能体”。以后存起来简单，但发布前又要动很多文件，再跑一轮完整的测试。
6. **它的对话怎么读？** 推荐 A，到第 7 步再做。
   - A. 读 `transcript.jsonl`，看不懂的行跳过，和现在对另外两家一样。桌面版的也可能读得到。代价：格式随时会变。
   - B. 用 ACP 的 `session/load`，由它把对话重放给我们。是公开的协议，但只有命令行版的对话，每次都要启动它。
   - C. 不读，只靠钩子。工位有它，看板没有。

## 6. 风险

**条款**

- 现在允许，但写法改过：论坛上有人说，10 月底的常见问题还写着个人套餐不支持套在别的程序里。动工前和发布前各核对一次[条款][terms]。
- 论坛上有人说只用了官方命令行也被停用（没有核实）。界面上要写明：是用你自己的账号启动官方程序。
- **你的内容可能用来改进 Google 的产品**：条款写明会收集对话，人工也可能看到，不愿意就在它的设置里关掉。第一次派任务的询问里要写这一句。`agy acp` 有 `--disable-telemetry`，它管不管这一项，未知。

**会变的格式**

- 公开的：ACP、钩子、MCP、技能清单、`agy usage` 这个命令。没公开的：对话记录的内容、`agy usage --json` 的字段。没公开的只读，看不懂就跳过或写“未知”。
- 它自己会更新，两周 10 个版本。每次都查版本，低于最低版本就说明原因，不硬接。

**安全**：它会读没人检查过的内容，例如别人仓库里的说明文字，里面可能藏着指令。

1. **你同意之前可能已经运行的**：项目自带的钩子和 MCP 服务器。桌面版会先问信不信任这个文件夹（正在逐步放出）；命令行版启动时也问，但 `agy acp` 问不问，未知。所以派任务之前，由我们先看有没有 `.agents/hooks.json`、`.agents/mcp_config.json`、`.agents/plugins`、`.agents/agents` 和 `.gemini/config.json`，有就列出来，你同意才启动。
2. **绕过预演**：你在它的设置里允许过 `command(git)`，它就不问了，只剩我们的替身拦着。所以每个任务都要先见到替身起作用；没见到的，每条命令都问。
3. **沙盒**：命令行版的更新记录写着，沙盒里 `.git` 只读，提交做不成。但清理未跟踪的文件不需要写 `.git`，替身又可能不在。Codex 有过同样的问题。
4. **钩子的消息里有原话**：你最后说的一句、命令、文件内容。和现在一样，在那条命令里就丢掉。
5. **同一个文件，几个程序在写**：桌面版、命令行版和我们都会改 `mcp_config.json`。换上去之前再比一次，变了就从头来。

## 7. 还可以加

1. **把 ACP 写成通用的**：例如以后想接别的支持 ACP 的智能体，只加启动命令和几处差别，不用再写一套。推荐第 5 步就这样分文件，但先只接 Antigravity。
2. **技能页的检查**：例如 `.gemini/skills` 里的项目技能，Antigravity 不读；可以提示“移到 `.agents/skills` 就能用”。

## 8. 没有弄清楚的

- 第 2 步表里的 9 个问题。
- 装桌面版时附不附带 `agy`。
- 它给自己运行的命令加了什么记号。没有的话，“正在排队”认不出是它。
- Gemini 模型的费用怎么对上我们的价格表，尤其是它一次用两个模型（Orchestrator）的时候。
- 套餐名称已在 Linux 的 `agy` 1.6.4 核对。`session/new` 和 `session/resume` 的结果含 `_meta.antigravity.tier.name`，Windows 尚待验证。
- 公司账号（Workspace、Enterprise）。规则不同，这份方案只看了个人账号。

## 附录：现在哪里写死了两个

2026-12-26 数的，不含测试。`Agent` 只有 `Claude` 和 `Codex` 两种，写在 `domain/board/mod.rs`。

| 方面 | 位置 |
| --- | --- |
| 启动、模型、用量 | `engine/agents/mod.rs`、`workspace/tasks/mod.rs`（`program_of`）、`workspace/agent_models.rs`、`domain/agent_model.rs`（`AgentModels` 正好两个字段）、`ledger.rs`、`domain/work/spent.rs`（只会查 Anthropic 和 OpenAI 的价格） |
| 额度 | `workspace/plans.rs` 的 `AGENTS`，长度写死为 2 |
| 工具 | `workspace/connect.rs`，按“是不是 Claude”分两路；等多久也按两个名字认 |
| 钩子 | `workspace/hooks.rs` 的 `AGENTS`、`follow/entry.rs`、`follow/event.rs`、`domain/follow/version.rs` |
| 对话 | `talks/`（`Places`、`Read` 各两个字段，`removal.rs`、`begun.rs`、`transcript.rs`、`log/`）、`workspace/talk.rs`、设置里的 `read_claude` 和 `read_codex` |
| 工位 | `domain/work/presence.rs`、`whole.rs`、`desks/now.rs`、`desks/stays.rs`、`workspace/bonds.rs`；排队的 `Who` |
| 页面 | `api/types.ts`、`api/boardTypes.ts`、`api/queue.ts`、`logic/agents.ts`、`logic/tasks.ts`、`logic/talkSources.ts`、`logic/cardWords.ts`、`logic/follow.ts`、`logic/usage.ts`、`lib/agentModels.ts`、`lib/actors.ts`、`desks/Face.tsx`、`desks/CardBody.tsx`、`board/Background.tsx`、`follow/HookCard.tsx`、`tasks/NewTaskForm.tsx`，和 `services/` 里的三个 |
| **存进文件的** | `settings.json`（`default_agent`、两个许可）、`board.json`（卡片的来源）、看板的 `more.json`（认领、见过的对话、垃圾桶）、`tasks/`、`queue.json`。都拒绝不认识的值，所以才有第 5 节第 5 条 |

已经是一张表的只有技能：`skills/agents.rs`，加一个智能体就是加一行。

## 来源

都是 2026-12-26 读的。

- 官方：[ACP][acp]、[无界面模式][headless]、[钩子][hooks]、[MCP][mcp]、[技能][skills]、[自定义的位置][discovery]、[模式][modes]、[权限][permissions]、[沙盒][sandbox]、[文件夹信任][trust]、[插件][plugins]、[对话][conversations]、[额度][usage]、[登录][auth]、[条款][terms]、[常见问题][faq]、[更新记录][changelog]、[命令行的更新记录][cli-log]、[命令行的发布页][releases]、[Google AI 套餐在别的程序里][pilot]、[Gemini CLI 的公告][gcli]、[停用说明][gcli-end]、[ACP 协议][protocol]
- 只当线索，没有核实：论坛上关于[从别的程序启动][forum-start]和[被停用][forum-stop]的两个帖子

[acp]: https://antigravity.google/docs/ide/extensions/acp
[headless]: https://antigravity.google/docs/cli/headless
[hooks]: https://antigravity.google/docs/hooks
[mcp]: https://antigravity.google/docs/mcp
[skills]: https://antigravity.google/docs/skills
[discovery]: https://antigravity.google/docs/customization-discovery
[modes]: https://antigravity.google/docs/cli/modes
[permissions]: https://antigravity.google/docs/permissions
[sandbox]: https://antigravity.google/docs/sandbox
[trust]: https://antigravity.google/docs/workspace-trust
[plugins]: https://antigravity.google/docs/plugins
[conversations]: https://antigravity.google/docs/cli/conversations
[usage]: https://antigravity.google/docs/cli/commands/usage
[auth]: https://antigravity.google/docs/install
[terms]: https://antigravity.google/terms
[faq]: https://antigravity.google/docs/faq
[changelog]: https://antigravity.google/docs/changelog
[cli-log]: https://github.com/google-antigravity/antigravity-cli/blob/main/CHANGELOG.md
[releases]: https://github.com/google-antigravity/antigravity-cli/releases
[pilot]: https://aistudio.google.com/docs/google-ai-plan-in-other-apps
[gcli]: https://developers.googleblog.com/an-important-update-transitioning-gemini-cli-to-antigravity-cli/
[gcli-end]: https://developers.google.com/gemini-code-assist/docs/deprecations/code-assist-individuals
[protocol]: https://agentclientprotocol.com/protocol/v1/overview
[forum-start]: https://discuss.ai.google.dev/t/183051
[forum-stop]: https://discuss.ai.google.dev/t/197943
