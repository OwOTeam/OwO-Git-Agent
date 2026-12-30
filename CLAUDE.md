# CLAUDE.md — OwO! Git Agent 开发约定

权威设计见 [docs/DESIGN.md](docs/DESIGN.md)。本文件只写项目差异和高频注意事项。
从接到任务到发布的流程、颜色和部件怎么选、多个对话怎么配合，见项目技能 [owo-git-agent](.claude/skills/owo-git-agent/SKILL.md)，**每次开工先读它**。

## 动手之前

1. 开发前加载 `software-engineering` skill，整个项目严格按它执行（所有者 2026-12-24 的要求）。确实不适用的条款写进下面的“差异”并说明理由，不能悄悄跳过。
2. 涉及界面时，先看改的是哪一套，只加载对应的规范，**不要混用**：

   | 界面 | 文件夹 | skill |
   | --- | --- | --- |
   | 玻璃 | `web/src/glass` | `clear-glass-ui` |
   | 经典 | `web/src/classic` | `ui-ux-design` 和 `owo-frontend-ui-release` |

3. 改动 AI 接入时加载 `claude-api`，并核对 OpenAI、DeepSeek 的现行文档。
4. 某个 skill 加载不到时告诉用户，不要凭记忆代替。
5. 优先级：用户当前的要求 > 本文件和设计文档 > skill 默认值。
6. 加载 skill 不等于获准提交、推送或发布。

所有者熟悉 Go，正在通过本项目学习 Rust：代码保持直白，少用宏、复杂泛型和显式生命周期；解释时与 Go 对照。

## 档位与差异

B 档。与规范的差异：

- 允许直接提交主干：只有一个开发者，推送到主分支会触发 CI，单改 Markdown、`docs/images/` 里的图片或许可证除外。
- 引擎的直接依赖超过 5 个，理由见 ADR-0003。
- 接口没有限流：只监听本机，且只有一个用户。
- 没有指标和链路追踪，只有日志，理由见设计文档 5.8 节。
- 经典界面的侧边栏宽 280px（规范 200 到 224px），因为要显示项目名、分支和标记。鼠标操作时列表行高 32px（文件树 28px）、控件 36px；触屏时都是 48px。
- 玻璃界面与苹果指南有意不同的地方列在设计文档 7.2 节。
- 变更记录的标题用 Keep a Changelog 的格式 `[版本号] - 日期`，不用规范的 `v<版本> — <日期>`；`scripts/check_versions.py` 按它取出发布说明。

## 结构与依赖方向

```
crates/domain   纯规则：解析 Git 输出、冲突块、建议、提示词、错误码、脱敏、密钥的规则（`secrets/`）和有多急（`leaks/`）、模型价格。没有 IO，也不碰 JSON
crates/engine   运行 git、读写文件、连接模型；agents/ 启动 Claude Code 和 Codex；queue/ 让重的命令排队；workspace/ 是用例层
crates/app      HTTP、命令行、日志、安装、内嵌界面。处理函数只做翻译，不写规则
web/src/logic   两套界面共用的全部行为
web/src/features 两套界面共用的面板：签名、标签、skills、图标、文件预览、就地编辑、文件树、忽略规则、代码编辑器、wiki、GitHub、右键菜单、提交详情、工具窗口、排队、工位、终端、贡献者、占用空间、依赖包、外部的智能体、拦住它们的 Git、接管文件夹、工作目录、子模块、AI 对话、AI 用量、额度预测、AI 服务、MCP 服务器和市场、任务、引导、加星的道谢；通过 parts/kit.tsx 的 Kit 使用各界面的控件
web/src/parts   共用的小部件，不依赖 logic
web/src/glass   玻璃界面：只有外观和排列
web/src/classic 经典界面：只有外观和排列
web/src/i18n    三种语言的文案，两套界面共用
skills/         随程序发布、给使用者的技能包；开发本项目用的技能在 .claude/skills
desktop/        自己的窗口（Electron），可选；只管窗口，没有业务
website/        公开的产品网站，和程序没有共用的代码；做法见 docs/guides/website.md
```

只能 app → engine → domain，以及 界面 → features → logic → api / lib。`glass` 和 `classic` 互不引用。`scripts/check_layers.py` 会检查，也会检查 Rust、网页源码、浏览器测试和脚本的文件行数，上限 400 行。复制来的 `scripts/check_ui.py` 例外。

**新功能先写进 `logic/`，再在两套界面里都加上。** 浏览器测试对两套各跑一遍，缺一套就失败。

## 常用命令

```bash
scripts/setup.sh            # 构建并安装到当前用户（Windows 用 scripts/setup.ps1）
scripts/check.sh            # 全部检查，约 20 分钟，大部分是浏览器测试
scripts/check.sh --quick    # 跳过内嵌界面的构建和浏览器测试，仍检查 Rust 和桌面外壳
python3 scripts/caches.py   # 各个工作树的编译缓存占多少；--trim 清旧结果，--clean 全清
python3 scripts/merge_json.py git rebase main   # 变基时按键合并接口说明和译文，不报假冲突
python3 scripts/measure_memory.py   # 另开一份发布版，量 7 分钟内存（上限 400 MB）；--compare <旧程序> 比较回答
cargo test -p owo-git-engine --test integrate   # 只跑一组测试
cargo run -p owo-git-agent -- serve   # 运行服务
npm --prefix web run dev    # 界面热更新（5421），代理到 7421 的服务
npm --prefix web run e2e -- look --project glass   # 只查一套界面的外观
SCREENSHOTS=/tmp/shots npm --prefix web run e2e -- look   # 生成截图
PHONES=1 npm --prefix web run e2e   # 手机宽度也测，平时跳过
desktop/scripts/test.sh     # 测试自己的窗口，不会弹出来（Linux）
```

浏览器测试默认用本机已安装的 Chrome，可用 `PLAYWRIGHT_CHANNEL` 指定浏览器通道。测试默认启动 `target/debug/owo-git-agent`，也可用 `OWO_GIT_AGENT_BIN` 指定构建结果。`check.sh` 会先构建再跑；`--project glass` 和 `--project classic` 可分别运行，电脑忙时用 `--workers 4` 降低并发。

用开发服务器时，先运行 `owo-git-agent link`，把链接里的 `7421` 换成 `5421`。

`check.sh` 也为 Windows 和 macOS 做编译检查，但不能在本机运行它们；实际运行由 `.github/workflows/ci.yml` 负责，macOS 只在手动时跑（`-f only=macos-15`），因为先不提供它的安装包。远程的浏览器测试分成 5 份同时跑（`--shard`）；哪一份超过 20 分钟，就再多分一份。

## 注意事项（都踩过）

Git 和服务：

- Git 的输出会随系统语言变化。所有调用都经过 `git/run.rs`，它固定英文环境；不要在别处直接启动 `git`。
- 启动任何命令行程序都要经过 `engine/hidden.rs` 的 `hide`，否则 Windows 每次都闪一个黑窗口。`check_layers.py` 会检查；确实不需要的写进它的 `VISIBLE` 并说明原因。Windows 上由系统启动的一律指向 `owo-git-agent-start.exe`（`app/src/bin`），不要指向主程序。
- `cargo run` 和测试用的都是主程序；`app/src/bin` 里的小程序只装到 Windows 上。安装、更新、备份和卸载要一起处理的文件写在 `install/<系统>.rs` 的 `BESIDE`。
- 在 Windows 上找 Git 附带的程序（`gpg`）用 `Git::finds_program`，不要只靠系统路径。启动它时把它的文件夹加进 `PATH`，否则它找不到自己的运行库。
- 联网的 Git 命令只经过 `Git::execute`，推送只经过 `Git::deliver`：前者读进度、超时后连它启动的程序一起结束，后者在中断后先问服务器收到没有。只结束 `git`，`ssh` 会接着传，“超时”的推送照样送到。
- 要整组结束的程序用 `engine/tree.rs` 的 `Ending`，不要只用 `kill_on_drop`。
- `GIT_LITERAL_PATHSPECS` 只在命令含 `--` 时设置。全局设置会让 `git stash --include-untracked` 漏掉文件。
- 复制 Git 的索引只用 `git/snapshot.rs` 的 `copy_index`，它把时间一起带上。副本的时间一变新，Git 就不再复查同一秒内改过、大小没变的文件，快照会漏掉它们。
- 把索引用到别的文件夹（演练的副本）时，里面记的大小不再对得上，Git 会不看内容就说“改过”。用 `rehearse/copy.rs` 的 `forget_sizes`，并且不要让 Git 在副本里转换换行（设计文档 5.43）。
- Git 报告的是文件夹的真实位置。拿它和自己记的路径比较之前，两边都先经过 `engine/true_path.rs` 的 `true_path`，否则路径里有链接时（macOS 的 `/tmp` 就是）会认不出来。引擎里不要直接用 `canonicalize`：Windows 会在前面加 `\\?\`，Git 不认，子模块和已经不在的工作树都因此出过错。`check_layers.py` 会检查；测试里也用它，路径用 `join` 一段一段拼，不要写死 `/`。
- rebase 时 Git 的 ours / theirs 含义相反。界面只显示 `SideRole` 对应的说法。
- 改动仓库的接口必须用 `git_exclusive`；访问远程用 `git_with_remote` 或 `lock_remote`，否则卡住的服务器会挡住提交。锁按仓库分，同一个仓库的几个 worktree 共用一把（`workspace/locks.rs`），不要按项目编号另建锁。
- 打开的可能是项目的另一个工作目录（worktree），它的编号不在项目列表里。运行 Git 用 `repo(id)`；按项目保存的东西（看板、任务、对话、标记、用量）用 `project(id)` 或 `project_id(id)`。界面里对应 `useFamily().home(project)`（设计文档 5.65）。
- `finish_changes` 把写请求交给独立任务，关窗口也不会让已经开始的 Git 操作中途结束。`/api/v1/mcp`、`/api/v1/agents/tries`、`/api/v1/agents/holds` 和 GET 请求直接处理。AI 请求相反：断开就取消，避免继续计费；“问 AI”在切页和收起面板时由页面保留同一个请求。
- GitHub 的令牌只能发给接口地址；要请求别的地址（日志、下载）就不带令牌。`github/mod.rs` 的 `request_to` 会带上令牌，用之前先核对地址。
- 删掉整个文件夹之前，先用 `git/inner.rs` 查里面有没有别的 Git 仓库，并让用户看到：它们不进提交，也不进备份。被忽略的文件也一样，用 `Git::only_here`。没有提交的仓库还会让 `git add --all` 整个失败，要存快照就用 `Git::snapshot`，它会绕开。
- 新的推送入口要带上 `Git::submodules_on_push`（`send` 和 `carry_out` 已经带了），否则用户的设置会让 Git 把子模块一起推出去，演练里却看不到。
- `.gitmodules` 里的名称、路径和地址都不可信，用之前先过 `domain/submodule`；联网的命令带 `GIT_ALLOW_PROTOCOL`，更新固定带 `--checkout`。不用 `submodule foreach`、`--recursive` 和 `--force`（设计文档 5.66）。
- 拆远程地址只用 `domain/address.rs` 的 `split`，不要自己找 `@` 和 `/`；`clear` 是假的就当作不认识。子模块的文件夹可能不在，读它的历史用 `Git::of_history`（设计文档 5.66）。
- 删掉一个 worktree 之前还要用 `Git::submodule_losses` 查子模块：没推送的提交、没提交的文件、备份和忽略的文件会跟着文件夹一起没有。清理 worktree 的记录也一样（`losses_with_record`），不要用 `git worktree prune`，它会清掉所有不在的。显示差异用 `Difference` 或 `FileContent`，不要直接用 `Diff`，否则子模块只剩两行编号（设计文档 5.67）。
- 程序自己的 Git 命令不碰子模块：`Git::command` 关掉了 `submodule.recurse`，只有获取除外。要动子模块就走 `workspace/submodules`，它先问用户。
- 子模块可以是列表里的一个项目。它的 AI 许可是自己的，不要用主项目的；它的 `.git` 是文件，要读里面的东西用 `own_storage`，不要直接拼 `.git/…`。从项目里删掉子模块或工作目录之前，先用 `listed_in` 查里面有没有列表里的项目（设计文档 5.68）。
- 往项目里写文件先过 `inside` 和 `real_folder`：前者挡住 `..`，后者挡住符号链接。
- 日志里不要写提交说明、代码、提示词和完整的命令参数。GitHub 令牌、GPG 密钥和口令也不行。崩溃时的话也不行，里面可能带着正在读的内容：`JoinError` 只经过 `EngineError::broken`，不要对它用 `to_string`。
- 测试不能碰到使用者的真实配置（`has_gateway` 会读 `~/.claude/settings.json`，所以检查脚本把 `CLAUDE_CONFIG_DIR` 指到空文件夹；直接跑 `cargo test` 时自己带上）：浏览器测试用临时的 `GIT_CONFIG_GLOBAL` 和 `GNUPGHOME`，`gh`、GitHub 和 skills.sh 用替身（`e2e/outside.ts`、`e2e/hub.ts`）。推送到 github.com 的测试用 `hosted()`，它让一个本地脚本代替 SSH；不要让测试连真的 GitHub。用到替身的测试必须取 `outside`，否则它不启动。
- 只跑某个浏览器测试时写完整文件名，例如 `e2e/hub.spec.ts`：`hub` 会匹配到文件夹名里的 `github`。
- Claude Code 和 Codex 的对话记录没有公开格式，只读，只取需要的字段，读不懂就跳过（`talks/`）。唯一会删除它们的是 `talks/removal.rs`：只删看板垃圾桶里、用户看过清单并确认的（ADR-0034），一个对话的几个文件一起删或都不删（`removal/aside.rs`，没删完的下次读取时改回原名），不要加别的入口。判断一句话是不是用户说的，只用 `talks/words.rs`。用量从同样的记录里数（`talks/used.rs`），只留数字、时间、模型和文件夹，不进账本；算法变了就把 `workspace/talk_usage/shelf.rs` 的 `RULE` 加一（ADR-0065）。日志里不写对话内容。测试的对话放在 `<数据文件夹>/agents/`，不会读到真实的。
- 动作是大家共用的（`Arc<Act>`）：先看要不要改，再用 `Arc::make_mut`，不要对每一条都调用，也不要 `Act::clone` 整份复制，否则服务又会占到 1 GB（ADR-0070）。
- 每隔几秒就从对话记录算一遍的内容，入口写在 `workspace/from_records.rs`，由 `OneThread` 在固定的线程上算；不要在里面做会卡住的事（长时间的同步读写、`sleep`），一个卡住，所有项目都要等。
- 只为了少读一次而留在内存里的内容要会过期，写进 `workspace/forgetting.rs`；不能重读的（钩子的步骤、“撤销”用的卡片）不能放进去。
- 改写其他程序的设置文件时只动一个条目，读不懂就不写（`skills/switch/write.rs`）。JSON 和 TOML 都不要解析后整份写回，用 `skills/patch.rs` 的 `patched` 和 `patched_toml`，它们只改原文里的那一处；`toml_edit` 自己写出来的会丢掉 CRLF。
- 终端的输入输出、和模型的对话都不写日志。
- “问 AI”的模型能用工具：自带的只读，Git 只能提议（`domain/proposal.rs` 的白名单），MCP 工具第一次用时询问。模型读到的内容不可信，不要给它加能直接改东西的工具。
- 外部智能体的暂停存在 `outside-agents.json`，不要并进设置：设置是整份保存的，旧窗口会把它改回去。它们报的名字先过 `domain/visits.rs` 的 `Visitor`，不要直接显示；清单只记做了什么，不记参数和回答。
- 外部智能体新增工具时核对 `workspace/tools.rs` 的 `reads_project` 和 `tests/read_consent.rs`。先等项目读许可再读内容、生成报错或预演。项目读取、互看对话正文、Git 操作各有自己的许可。项目设置保存走 `update_listed`，否则等待中的调用收不到决定（设计文档 5.140、5.142）。
- 外部智能体的 `request_git` 只提出申请，同意只能来自 `POST /agents/requests/{id}`，不要给工具加同意的入口。“问 AI”的提议和它共用 `workspace/proposals.rs`，改一处就两边都测。给人看的命令和预演先过 `domain/hidden.rs` 的 `revealed`，给 `Rehearsal` 加文字字段时也要加进去。
- 外部智能体的 `/api/v1/mcp` 连接断开时，未决定的许可和申请停止等待。所以那里的工具不能自己改东西，要改的另起 `changes` 任务；执行已批准的 Git 命令只走 `workspace/requests`。
- `codex mcp add` 会重写我们的那一段，所以每次接上后都要重新写 `tool_timeout_sec`。值的类型写错会让 Codex 整个打不开，写完必须读一遍。Claude Code 的 `timeout` 用毫秒，已有条目要先读取、移除再用 `claude mcp add-json` 写入，失败时恢复。Antigravity 的 `timeoutSeconds` 用秒，只修改自己的 MCP 条目。对应代码在 `workspace/connect/`。
- MCP 市场的内容不可信：命令只在 `domain/mcp_market` 里拼，用允许清单，不要让目录决定运行哪个程序，也不要在用户点“运行一次”之前启动什么。给用户看的命令只用 `Way::shown` 或 `Shown::of`，页面不要自己拼。读写它的命令、来历和密钥时拿着 `Servers::whole`；改 MCP 服务器只传改了的字段（`ServerChange`）。目录的地址只在 `engine/mcp/market.rs` 的 `ADDRESS`。测试不能问真的目录，也不能启动真的 `npx`、`uvx`、`docker`：引擎用 `tests/common/directory.rs`，浏览器测试用 `e2e/directory.ts`。
- MCP 服务器的令牌和 ChatGPT 的登录信息和密钥一样对待：只进密钥环，不进日志，也不给界面。ChatGPT 的通行证只发给 `chatgpt::API`。
- 密钥只经过 `SecretStore` 读写。`get` 出错（`key_unreadable`）是“读不到”，不是“没有”：不要用 `.ok()` 或 `unwrap_or_default` 把它变成没有，也不要在这时新建、覆盖、删除，或改用另一个密钥、另一个账号（设计文档 5.36）。测试用 `tests/common/keyring.rs` 的替身。
- 向模型提问一律经过 `Workspace::ask`，它负责记账；不要直接调用 `ai::ask`。查不到的价格是“未知”，不能当作 0。
- 界面里让模型写一段内容，用 `logic/writer.ts` 的 `useWriter` 和 `features/WriteWithAi.tsx`，不要把写到一半的放进视图自己的状态：换个视图就丢了，还停不下来。结果在 `write` 里放到它该去的地方，那时视图可能已经不在。
- 界面里要获取、拉取、推送，只用 `logic/pull.ts` 的 `useFetchOf`、`useFetchEach`、`usePullOf` 和 `logic/push.ts` 的 `usePushOf`，不要直接请求接口：它们经过 `logic/transfers.tsx` 的 `watch`，否则同一个结果会说两遍，断线也没有说明。
- 对话做没做完只看 `Seated::outcome`（设计文档 5.129），清单、工位和提醒都用它，不要另写判断。
- 智能体的钩子（`engine/follow`）说的只能用来显示，不能因为它执行、同意或发送任何东西。`entry.rs` 里的命令一个字都不要改：Codex 会要用户重新确认。钥匙（`ear.json`）不进日志，也不给界面。
- 拦 Git 的钩子是另一条命令 `agent-hold`（`engine/hold`，设计文档 5.126），`entry/hold.rs` 的文字同样一个字都不要改。它只在三种时候打印：不同意、服务证明了自己却没有给出能用的回答、`go`；别的情况一律不出声、以 0 结束，否则智能体的每条命令都会被拦。服务不在才放行并记一笔；服务在的时候，拿不准的一律问，不要加“出错就放行”。命令只在服务证明自己以后才交出去。用户 600 秒、钩子 640 秒、条目 660 秒的先后不能反：智能体先放弃，命令会照常运行。
- 同一个 `agent-hold` 条目也检查保留额度（5.141），只在 `reserve-gate.json` 有效且服务再次证明并确认到线时拒绝，收尾命令仍要走原有的 Git 询问，关掉其中一项不能拆掉共用条目。启动另一家智能体时查被启动方的额度。
- 钩子拦下的命令由智能体自己运行，本程序只回答。怎么问、怎么等只在 `requests/deciding.rs`，不要另写；读一行命令只用 `git_command/inline`（Git 用 `git_from`，额度用 `reserve_targets`），改了它就用 `ROUNDS=6000 SEED=<任意数>` 多跑几次 `tests/shell_words.rs`。放行只能是 `Verdict::Go`，并且整行都给用户看过；看不到的部分用 `Partly`。`gate.json` 的两把钥匙和命令本身不进日志，漏看的清单（`missed-commands.jsonl`）只记操作的种类。
- `agent-step` 在 `main` 的最前面处理，不能打印，不能失败，也不要在它前面加准备工作：智能体每一步都会运行它。
- 一次写的几件（`workspace/batches`，设计文档 5.149）：“采用”只提交到任务自己的分支，提交进了项目的 HEAD 才算完成，只用 `Git::is_in_head` 判断，不要用 `holds`（它把已经清掉的提交当作在）。每件的状态只从任务推出来，不要另存。`batches` 的锁只在读写文件时拿着，不能拿着它等 `begin_task` 或 Git。
- 触发 Git 的操作先演练，把结果告诉用户，同意后才执行。新功能也一样：在 `workspace/forecast/plan.rs` 的 `Plan` 里加一项，界面用 `logic/rehearsed.ts` 的 `useRehearsed`（拉取和推送用 `logic/pull.ts`、`logic/push.ts`），处理函数取 `Seen` 并在拿到锁之后调用 `is_still`。同一个操作的所有入口都要走这里，侧边栏的右键菜单就漏过一次。
- 演练和执行必须是同一个函数。副本由 `Git::cut_off` 断开所有连接；要问远程时用 `git/rehearse/contact.rs`。
- 界面里任何改动仓库的操作，完成后调用 `lib/changed.ts` 的 `announce`（`useProject` 的 `refresh` 就是它），否则别的视图还显示旧内容。读取仓库的视图用 `useChanged` 登记自己的 `reload`，不要在操作里逐个刷新。
- 测试里两个父提交、内容和时间都相同的提交，编号也相同。要比较两个提交时，先让分支有差别。
- 任务使用 Claude Code 和 Codex，两个接口都翻译成 `agents/mod.rs` 的 `Order` 和 `Event`，其他地方不要判断是哪一个。连接、额度和 Skills 可支持更多智能体，连接和额度用 `domain/programs.rs` 的 `Program`，任务用 `domain/board` 的 `Agent`。改动后用真程序跑一遍：替身测不出推送漏洞和丢失的停止。
- 把用掉的分到哪一天，只用 `domain/zone.rs` 的 `Zone`，页面用 `lib/calendar.ts` 的 `clock` 传时区；不要自己拿时差去加，夏令时的另一半年会差一天（ADR-0075）。
- 接着一个 Claude Code 的对话时，它的累计可能不从零开始：用户在终端里接着说过、又正常退出就会这样。所以先问 `get_usage`，再说话（`agents/claude/count.rs` 的 `begins_at`，设计文档 5.42）。升级 Claude Code 以后用真程序核对一次。
- 订阅的读数只经过 `Plans::learn`，预测只写在 `domain/pace`，从最后一次读数算起（ADR-0056）；页面不要自己按“现在”再算一遍，否则会一直跳。浏览器测试用 `e2e/limits.ts` 摆出各种额度。
- 给智能体的进程一律用 `agents::command` 启动，它负责清理环境变量和禁止推送。不要把界面的令牌交给智能体。
- 预演在用户同意之前执行智能体给的命令，所以不能运行命令里夹带的程序。给 `git/rehearse` 加选项或设置之前，先确认它不会启动任何东西，并在 `starts_no_program_that_an_agent_brings_along` 里加一条。
- 智能体的模型和档位只用 `domain/agent_model.rs` 的 `AgentModel`，存之前和用之前都查 `is_valid`：它们会成为命令的参数。订阅模型列表问智能体（`agents::offers`）。API 和本地模型走 `workspace/relay/models.rs`（设计文档 5.144）。订阅是否另计费由 `plan::Payer` 判断（5.102），转发任务按实际来源计费。
- 智能体给的路径先过 `Git::reach`，副本里的下一条 Git 之前先比 `Git::seal`。允许清单里加了会带路径的选项时，`trial::parse` 要能把它的值认成路径。
- 用户同意之后、执行之前，比较 `Git::basis`。新的一类操作要在 `basis.rs` 的 `needs` 里写明它依赖什么；拿不准就多写。
- 新的 Git 命令要在 `domain/git_command.rs` 里归类，否则每次都会当作“没法预演”来问。会删掉或换掉别处内容的（工作目录、子模块、另一个仓库），在 `rehearse/apart.rs` 里列出会丢什么，并在 `tests/spare_work.rs` 或 `tests/spare_submodules.rs` 加一条。判断一条命令是不是关于这个项目的，只用 `Git::about`。
- 测试不能启动真的 Claude Code、Codex 和 Antigravity，会用掉使用者的额度：引擎用 `with_agents`（会默认关掉 `agy`，要用替身再调用 `with_antigravity`），浏览器测试用 `OWO_GIT_AGENT_CLAUDE`、`OWO_GIT_AGENT_CODEX`、`OWO_GIT_AGENT_ANTIGRAVITY`，替身在 `crates/engine/tests/agents`。
- 排队的命令只由输入它的那个程序运行（ADR-0051）。不要加“替我运行一条命令”的接口，也不要把能执行的原文写进 `queue.json`。
- 测试里启动 `queue` 要去掉环境变量 `OWO_GIT_AGENT_QUEUED`：测试自己可能就在队伍里跑。

- 每一个会提交或推送的入口都要先经过 `Workspace::stop_secrets`，并带上用户同意的 `accepted`；界面用 `logic/secrets.ts` 的 `useSecretCheck` 询问。什么算密钥只写在 `domain/secrets`，不要在别处另写规则。智能体和“问 AI”的命令走 `Workspace::traces`，结果放进 `Rehearsal.secrets`。
- 找到的密钥只在 `PatchReader` 和 `screening.rs` 里经过。不进日志、错误和接口，要给人看只用 `hint`。
- 测试里的假密钥要拼起来写（`format!("ghp_{…}")`），否则 CI 里的 gitleaks 会拦下；`curl -u 名字:密码` 这样的命令也算，用 `concat!` 拼。它查整个历史，推送以后再改也没用。`.gitleaks.toml` 只放行 `domain/src/secrets/tests.rs` 里私钥的样例，和两个已经公开的提交，不要再加别的例外。
- 改了 `domain/secrets`，能认出以前认不出的内容时，把 `domain/leaks` 的 `RULES` 加一，历史才会重查。放宽“确定是密钥”的条件之前，先用几个真实仓库查一次误报：它会发系统通知。
- 系统通知会出现在锁屏上：只写项目名和密钥的种类。测试里不能真的弹出来，引擎用 `with_speaker`，程序用 `OWO_GIT_AGENT_SPEAKER` 指定替身。内容交给 `speak.rs` 的 `Words`，三种语言都写：Windows 上只有显示它的 PowerShell 知道系统的语言。

界面：

- 弹窗里要自动聚焦的元素用 `data-focus`，React 的 `autoFocus` 在 `<dialog>` 打开前执行，无效。
- `useEffect` 的函数体要加花括号。新版浏览器的滚动方法返回 Promise，会被当成清理函数。
- 高度固定的网格里，带 `min-height` 的行会被压扁，内容溢出。用 `grid-auto-rows: max-content`。
- 量位置或截图前先等动画结束，用 `e2e/checks.ts` 的 `settled`。
- 窄于 600 像素的测试默认跳过，由 `e2e/phones.ts` 决定：测试一把窗口变成手机宽度就到此为止。中途看一眼、后面还要接着查的用 `onPhone`，一个测试里循环几种宽度的用 `widths`，否则后面的检查会跟着漏掉。
- 截图测试一律用 `e2e/checks.ts` 的 `check`，它同时查溢出、裁切、对齐和无障碍。自己写截图函数会漏掉这些检查。对齐的规则在 `parts/edges.css`，由 `e2e/even.ts` 量；要先收集全部再改，就设 `EVEN_LOG=<文件>`，只记下来，不算失败。
- `parts`、`features` 的类名在两套界面里都生效。取名前先在两套样式里搜一遍，撞名时布局会悄悄变坏（`.keys` 就撞过）。标签颜色的类名（`TONES`，例如 `over`）单独出现时不能有样式：顶栏曾经也叫 `.over`，把“已取消”撑成了一大块。`tones.test` 会检查。
- 改了样式马上读尺寸时，先给那个元素写 `transition-property: none`。经典界面关掉动效后仍有 0.01 毫秒的过渡，读到的是旧尺寸；立体办公室因此不停重画过。
- 放大字号的测试要在页面加载后再设置字号，提前设置没有效果。
- `data-kind` 和 `.km` 在玻璃界面里属于“来源标记”，会改变位置和内边距。共用的部件用别的属性名（`features/storage` 用 `data-of`）。
- 压缩包只在内存里读，不解压到硬盘。它声明的大小和文件名都不可信；新格式要沿用 `archive/mod.rs` 的上限。密码只走请求头 `x-archive-password`，不进地址和日志。
- 测试用的压缩包在 `crates/engine/tests/archives`，由 7-Zip 和 Info-ZIP 生成，不要用自己的代码重新生成。
- 定时刷新的数据每次都是新对象，由它算出的内容会跟着重画，表现为闪烁。内容可能很长或要在后台计算时，给 `useResource` 传 `same`；测试用 `e2e/checks.ts` 的 `movedMeanwhile`。
- 网络图片只经过 `engine/pictures.rs`，它挡住本机和局域网的地址；不要另外发请求，也不要把地址写进日志。`useOnlinePictures` 只给项目自己的文字用，**不要给 AI 的回答用**：模型能把读到的内容写进图片地址（ADR-0032）。
- 依赖包的清单和锁文件来自项目，不可信：解析前先过 `packages/mod.rs` 的 `text_of`（个数上限），TOML 再过 `depth.rs`，否则一个很长的 `a.b.c…` 就能让程序崩溃；YAML 只经过 `yaml.rs`，它限制层数、不收别名。读它们用 `Git::small_file`。不要为了列出包去运行 npm、Cargo、Go 等包管理器（ADR-0052）。查不到的是“未知”，不支持的不能显示成“没有”。
- 图和公式只用 `features/preview/figures.tsx`，由显示文字的部件主动传入 `figures`；**不要给 AI 的回答用**。Mermaid 画出的 SVG 只能放进 `<img>`，不要插进页面；公式只经过 `lib/figures/mathml.ts` 的允许清单（ADR-0053）。
- 列出改动的文件用 `features/files/ChangedFiles.tsx`（“改动”页是 `ChangeLists.tsx`）。其他长路径清单用 `features/files/PathList.tsx`，沿用列表、文件夹、搜索和独立滚动区，见设计文档 5.132。记住收起了什么用 `lib/folds.ts` 的 `useFolds`，会合并的文件夹再加 `lib/tree.ts` 的 `openFolders`，否则收起的会自己展开。
- 显示代码一律用 `features/code.tsx`，不要直接写文字；它负责语言、后台上色和“太长”的说明。命令用其中的 `Command`；复制按钮旁边的用 `Address` 的 `command`。可写的多行文字用 `features/WritingField.tsx`，保留原生输入并按 Markdown 上色；已知文件语言的就地编辑用 `CodeField`，完整文件用代码编辑器。
- 经典界面的颜色只写在 `classic/styles/tokens.css`，数值以 `ui-ux-design` 为准，由 `scripts/check_classic.py` 比对。
- 代码编辑器在 shadow root 里，外面的样式进不去，颜色用 `--code-*` 变量传入（ADR-0015）。
- 页面的安全策略禁止内联样式：不要写 `style="…"` 的 HTML，也不要为了某个库放宽它。React 的 `style` 属性没有问题。
- 仓库里的内容不可信。显示它时要么用 `<img>`，要么先经过 `lib/markdown.ts` 的 `buildBlock`；不要直接写 `innerHTML`。
- Office 文件的元素前缀不固定，用 `lib/office/package.ts` 的 `kid`、`all`、`attribute` 按名称查找，不要写死 `w:p` 这样的名字。
- `xterm.js` 的版本固定。它要写样式，`features/terminal/styles.ts` 替它改写，其中一处用到库的内部结构；升级后先跑终端的测试。
- 分支和标签的名称用 `parts/Labels.tsx` 显示，不要自己写。经典界面换行显示全名，玻璃界面只占一行并滚动，由 `e2e/names.spec.ts` 检查。其他可能放不下的文字要有 `text-overflow: ellipsis`，滚动显示是自动的。
- 页面和窗口外壳之间的操作写在 `desktop/src/bridge.ts`、`desktop/src/preload.ts` 和 `web/src/lib/desktop.ts` 三处，由 `bridge.test` 比对。不要给页面加能读文件或启动程序的操作，也不要用 `--no-sandbox`。
- 玻璃界面的页面只用 `glass/Columns.tsx` 的 `Columns` 或 `Whole`（各处通过 Kit 的 `Panes` 和 `Page`），不要自己写 `<main>`，否则“问 AI”打不开。新增页面时加进 `e2e/ask-everywhere.spec.ts` 的清单。
- 工位的立体版（`features/desks/solid`）：只有这个文件夹能引用 `three`，站哪里、走到哪、从哪看都写在 `lib/floor`，不引用它。样子只由时刻算出来，不要存“走到一半”的状态。画布里不写项目和对话里的文字。不要用 `PMREMGenerator` 和环境贴图：没有好显卡时页面会停住好几秒。每帧都会变的数值不要当作形状的尺寸，每个新尺寸都会留下一份形状。
- 测试的浏览器没有显卡，工位默认是平面版。要测立体版，用 `e2e/graphics.ts` 的 `SOFTWARE` 和 `lendGraphics`；不要在程序里加绕过检查的开关。
- 页面顶部的 36px 在桌面窗口里属于标题栏。要占满窗口的元素放在 `#root` 里；高度用 `--page-height`，不要用 `100vh` 或 `100dvh`，否则弹窗会盖住标题栏。
- 点一下才出现或消失的内容不要硬切：`{open && …}` 外面包 `parts/Unfold.tsx` 的 `Unfold`，`<details>` 只用同一个文件的 `Details`（`smooth.test` 会检查），会增删或换位置的清单用 `parts/Gliding.tsx`，切换按钮的外层加 `useBrings`。该不该动只由 `lib/byHand.ts` 决定，不要自己判断；按位置画线的地方（对话的关系图）不能滑，只淡入（设计文档 5.125）。
- 行换到另一个清单要滑过去时，两边的 `Gliding` 用同一个 `flock`，行有相同的 `data-key`。`.gone-row` 是已经去掉的行的照片，按类名或文字找元素时别把它算进去。
- 量动画用 `e2e/frames.ts`：证明“它在动”用 `stepped`，它把动画停住再一步步往前推，电脑多忙都一样；证明“它不动”用 `film`，它逐帧记下位置；要停在一半看，用 `halfway`。
- 选择项目的下拉框用 `features/ProjectSelect.tsx`，不要另写 `<select>`。列表由页面画的下拉框（`appearance: base-select`）打开时，点别处和 Esc 只关列表：自己监听这两样的地方先问 `lib/windows.ts` 的 `listIsOpen`。
- 带建议的输入框用 `parts/PickField.tsx`，不要用 `<datalist>`：它在桌面窗口里不能滚动，长列表的后半截选不到。
- 弹窗一律用各界面的 `Window`、`Dialog` 或 `Alert`，它们用 `parts/useModal.ts` 处理焦点、Esc 和点空白处。会丢东西的确认、自己弹出来的询问和进行中的操作要加 `stays`；自己会保存的输入框加 `data-kept`。
- Chromium 会自己联网（下载词典等）。`desktop/src/main.ts` 的 `host-resolver-rules` 只放行 `127.0.0.1`，不要去掉；升级 Electron 后用 `--log-net-log` 查一次它还想连哪里。
- 用户同意之前会执行的东西只能用允许清单（`domain/trial.rs`、`domain/proposal.rs`），不要改成禁止清单：Git 的长选项能缩写，`--no-dry-run` 能推翻 `--dry-run`。判断一行命令时用 `git_command/shell.rs` 的 `only_git`，不要按空格拆；改了它就跑 `tests/shell_words.rs`，它和真的 bash 对照。改了命令的分类或清单就用 `ROUNDS=3000 SEED=<任意数>` 多跑几次 `tests/harmless.rs`。
- 滚动条的样子只在 `parts/scrollbars.css`，不要写 `scrollbar-width` 或 `scrollbar-color`（整条不要的用 `scrollbar-width: none`）：标准属性会让那里的规则失效。测试用的浏览器默认没有滚动条，要看它就像 `e2e/bars.spec.ts` 那样启动。
- 会删掉东西的按钮用 `kind="remove"`（经典界面自己的 `Button` 是 `tone="remove"`），停止或重跑一次运行用 `kind="caution"`（橙色），不要用 `quiet` 或自己加颜色。
- 按钮在忙的时候写 `busy`，不要自己加 `disabled`：`parts/usePress.ts` 会留住键盘焦点，并挡住再按一次和表单里的 Enter。不经过按钮的入口（快捷键、隐藏的提交按钮）要自己先看 `busy`。样式里写“不能按”时，`:disabled` 和 `[aria-disabled=true]` 一起写。按住不放的 Enter 和空格由 `lib/heldKeys.ts` 统一挡住，不要在单个按钮上另写。能接连出现的询问要用问题的编号作 `key`，否则焦点会留在上一个的“同意”上。同一个位置的按钮按下去就变成“发送”时，浏览器会接着把表单发出去；`usePress` 已经挡住，自己写的 `<button>` 没有。
- 开关、勾选框、单选和选文件的框，只要有时不能用，就用 `parts/Tick.tsx` 的 `Tick`：保存时写 `busy`，用不了时写 `disabled`，两样都有就分开写。`tick.test` 不许在 `<input>` 上直接写。
- 表示结果的标签（通过、失败、取消……）用 `parts/results.ts` 的 `RESULTS`，不要自己配颜色；测试用 `e2e/checks.ts` 的 `colourOf`。
- 操作之后的提示用 `notify` 的 `tone` 表示含义：做成了 `ok`，什么都没做或刚开始 `info`，要接着决定 `attention`，失败 `problem`。颜色在 `parts/results.ts` 的 `MESSAGES`。
- 界面上的说明最多一句：中文 28 个字，报错 34 个，英文和德文按比例，由 `scripts/check_texts.py` 检查。按钮写它做的事（“完成合并”，不写“继续”）；提醒只留四种：会丢东西、要花钱、会发到电脑外面、要用户同意。细节放进 Kit 的 `Disclose`；确实要长的写进脚本的 `LONGER` 并说明原因。
- 界面文字默认不能选中（`parts/selection.css`）。显示用户的内容时用已有的 `prose`、`mono`、`raw`，或者写上 `data-copyable`，否则没法复制。
- 指向外部网站的链接用 `parts/OutLink.tsx` 的 `GitHubLink`、`OutLink`，或者长得像按钮的 `LinkButton`，不要直接写 `<a>`。只有外观特殊的两处例外：仓库卡片、星标数；它们也要带 `target="_blank"` 和 `rel="noreferrer"`。
- 除了 Git 操作本身，改动项目文件的地方有：编辑器、就地编辑、wiki、看板的勾选、写回标签和写入新任务、解决冲突、加入 `.gitignore`、接管文件夹（`git init` 和建议的忽略规则）、子模块的条目和地址（`.gitmodules`，只经过 `git/submodule_edit.rs`，有没暂存的改动就停下）、skill 的项目开关和安装、任务的撤回。看板勾选和写标签前必须重新找到那一行（`workspace/papers.rs`），不要相信保存的行号。写入新任务和移动卡片只经过 `workspace/lists`：任何时候只有一份，出错要能去掉刚写的行（ADR-0035）。
- 项目里的文件只能经过 `Git::media_file` 交给系统的程序打开，并且只限声音和影片，因为打开文件也可能是运行它。见 `docs/DESIGN.md` 5.13。
- 看板的标记只用英文状态词（`domain/board/title.rs`），界面翻译成几种语言都不变。
- 看板卡片的标题和说明只通过 `Card::change`（用户改的）和 `Board::name`（用户同意的 AI 标题）来换。直接写 `card.title`，下次读取对话时会被规则换回去（设计文档 5.57、5.58）。
- 看板的新内容只加在 `board/beyond.rs` 的 `Beyond`，它存在第三个文件里。给 `Card`、`Board`、`Stage` 加字段或取值，0.1.0 就打不开看板；给 `CardMore`、`BoardMore`、`Trashed` 或 `Cause` 加，1.0.0 就打不开（ADR-0033、ADR-0068）。`Beyond` 里的条目用自己的类型，不用带 `deny_unknown_fields` 的。`tests/board_files.rs`、`tests/whole_talks.rs` 和 `tests/older_files.rs` 用抄下来的旧类型检查。
- 一个对话可以有几个文件。是不是同一个只用 `domain/work/goes_on.rs` 判断；比较对话的编号用 `Talk::is`，不要直接比 `id`；读一个对话用 `Library::transcript`，它把几个文件连起来（设计文档 5.122）。
- 程序自己收走一个对话、说它“不需要了”或“内容都在某一份里”之前，只问 `board/replaced.rs`（`has_all`）：每一条回答在写出来的那一份里都读得到。新的原因也要经过它；它说不准的留在看板（ADR-0068）。
- 用户移到垃圾桶的对话只记在 `board/binned.rs`，文件和卡片都不动，卡片由 `is_covered` 藏起来：直接遍历 `board.cards` 给人看的地方要先问它。归档只用 `Archived` 判断（`board/archived.rs`），归档的不进垃圾桶。Claude 桌面版的文件只由 `talks/app.rs` 读，只取三个字段，从不写（ADR-0069）。
- 文件里一行的卡片，编号的算法不能改，标记一变编号就变。`Board::recognise` 先认出原来的卡片，要在 `leave` 和 `merge` 之前调用；它配对靠推测，所以**写文件的请求不带卡片编号，带用户看到的那一行**：只用 `SeenLine::find_in`（`lines.rs`）决定是哪一行，界面用 `logic/cardLines.ts`，说不准就不写；只改看板的请求经过 `cards.rs` 的 `find_card` 或 `id_now`，界面用 `logic/cardRequests.ts` 发送并带上看板的 `numbering`；新的内容如果按卡片编号来记，就加进 `Board::renumber`，否则换了标记会丢（设计文档 5.107）。
- 打开模态弹窗用 `lib/windows.ts` 的 `showWindow`，不要直接调用 `showModal`，否则提示会被挡在后面。
- 显示浮在最上面的东西用 `lib/windows.ts` 的 `showOnTop`，不要直接调用 `showPopover`：它所在的弹窗可能正好关掉，浏览器会报错，整个窗口跟着出错。弹窗开着时，弹窗以外的都点不到，在最上面也一样：提示和右键菜单用 `useTopWindow` 放进那个弹窗里。
- 设置改了，页面马上就变，服务要过一会儿才知道。一改设置就向服务要东西的（例如网络图片），先等 `lib/inTurn.ts` 的 `allSaved`。
- 被忽略的文件只由 `ignore` 开头的接口列出，不要并进 `Git::files`：看板、Wiki 和 AI 都用它。唯一的例外是用户自己选的待办文件，由 `papers.rs` 的 `shelf_of` 单独加进去。
- 经典界面里盖住页面的部分用 `classic/cover.ts` 的 `useCover`，它负责焦点和 Esc；弹窗用各界面的 `Window` 或 `Dialog`，按钮放在 `footer`，不要放进会滚动的内容里。
- 引导用 `data-tour` 找到各个位置。改名或移走这些元素时，两套界面都要留着它。
- 引导短片的场景只用编好的数据（`features/guide/film/sample.ts`），不发请求，不读项目。它的时间都走 `logic/film.ts`，不要在场景里另设计时器，否则暂停不了。
- 加星的道谢（`features/thanks`）怎么动，只写在 `lib/thanks.ts` 的时间表里：每一行的最后一格要和 `thanks.css` 里不动的画一样，否则关掉动效的人看到的就不同。`thanks.test` 会检查。
- `Packed` 用 `gridRowEnd` 排列子项，子项不要自己设行。
- 一直在动的标记跟着 `lib/beat.ts` 的节拍走，不要另写不停循环的动画：每个都要一直重画，节拍也对不齐。只管这个窗口样子的开关放在 `lib/appearance.ts`，不加进 `Settings`（ADR-0059）。
- 点按钮打开的菜单用 `parts/Lifted.tsx`，不要自己写 `<div className="menu">`：提示在浏览器的顶层，会把普通元素盖住。按钮写着选了什么、点开是一个面板的用 `parts/Dropped.tsx`。收起时留下的照片带 `data-leaving`，按类名找菜单时别把它算进去。
- 玻璃只写 `--lens`、`--glass`、`--glass-tint` 这几个变量，照 `glass/styles/base.css` 的 `.glass`；底画在 `::before` 上的，那里要写 `--lens:inherit`，否则没有模糊。`--glass` 是最透明的那一头，对比度按它检查，改浅了 `check_ui.py` 会失败。边缘折射只给小块的玻璃（`lib/lens.ts`），不要给整页的面板。
- 提示固定在右上角，位置只在 `parts/OnTop.tsx` 决定，两套界面一样（所有者指定）。不要让它避开某个按钮，也不要在显示时移动它（唯一的例外：提示出现以后顶栏换成两行，由 `lib/windows.ts` 的 `barsChanged` 说一声）：新的排在下面，关掉的先留着位置（`lib/notices.ts`）。测试用 `e2e/checks.ts` 的 `inItsPlace`。新的弹窗在关闭按钮上写 `data-close`。
- 要填本机文件夹的地方用 `features/FolderField.tsx`，不要直接写 `<input>`。添加项目只经过 `logic/adding.ts`：`useAdding` 说清哪些是新的、哪些本来就在列表里；点一下就打开的用 `addToOpen`。
- 给人看的程序名带 `(Community)`：`install/mod.rs` 的 `SHOWN`、`desktop/src/name.ts`、`web/src/lib/version.ts` 的 `SHOWN_NAME`。文件夹和 `productName` 用不带它的 `NAME`，改了的话更新会找不到旧程序；只有 macOS 的 `.app` 带着，因为访达显示的就是文件名，而那里不自己更新。
- 每次打开的社区版提示在浏览器测试里默认关掉（`e2e/world.ts` 的 `tellsEdition`），否则挡住所有测试；打开时自己出现的窗口按顺序写在 `features/guide/Opening.tsx`，一次只出现一个，并且等已经开着的窗口关掉（`useFreePage`）：刚打开就点关闭时，“关闭窗口”的询问先出现，提示曾经盖住它的按钮。
- 旧版本更新时会调用新版本的 `install --shell`、`serve --port` 和 `open --wait --in-tray`，不要改名或改变意思（ADR-0022）。
- 往用户的项目里放通用技能包只经过 `skills/pack.rs`：它判断有没有被改过、会不会写到项目外面。放的是链接，指向数据文件夹里唯一的一份；链接含有本机路径，必须用 `Git::hide` 挡在 Git 外面。没得到同意的项目不自动更新。
- 新的弹窗如果会自己出现，要等别的弹窗关闭（`logic/skillPack.ts` 的 `PackOffer`），并在 `e2e/world.ts` 里默认关掉，否则会挡住其他测试。
- 打开之后才加载的部件用 `parts/part.tsx` 的 `part`，其他 `import()` 用 `lib/later.ts` 的 `later`，不要直接写 `lazy`；`later.test` 会检查。网络一变，Chrome 会中断正在加载的文件，本机的也算（设计文档 5.18）。后台程序（`Worker`）没加载成时也要能重来。
- 写剪贴板只用 `lib/clipboard.ts` 的 `toClipboard`（要提示就用 `logic/copy.ts` 的 `useCopy`），`clipboard.test` 会检查：浏览器只让最前面的窗口写，用户点了复制马上切走就会报错。要向服务取的内容先取好，点了才能立刻写。
- 只存在内存里的输入要用 `lib/unsaved.ts` 的 `keepsText` 登记，否则更新后重新加载页面会丢掉它。换个视图也要保留的，用 `lib/kept.ts` 的 `useKept`，它会自己登记。
- 编辑文件的请求必须带上用户看到的旧内容（`edit_lines`），否则会覆盖别处的修改。
- 改项目设置只用 `changeProject`，改全局设置只用 `saveSettings`，并且只传改了的字段：它们先读最新的再写。整条写回会把别的窗口刚收回的许可又写成允许。字段里面还分几份时（例如 `agent_models`），传一个从最新的值算出改动的函数。
- 已经发布的版本会读的文件（`Settings`、`RepoEntry`、`Plan`、`Task`、看板、对话和里面的预演）不能直接加字段：旧版本遇到不认识的就打不开，而更新失败会自动退回它。结构从 1.0.0 起固定（ADR-0061）。新内容写进另一个文件（`store/more.rs`、ADR-0059），`*.more.json` 1.0.0 也会读，同样不能加。`tests/older_files/still_read` 用 1.0.0 的类型（`version_1_0_0`，永远不跟着改）读现在写出的文件，多了字段或取值就失败；新字段确实写在别处时，加进那里的 `KEPT_ELSEWHERE` 并另写一个测试。
- “问 AI”的读数只写第三个文件 `chats.context/`，本地上限只认实际可用长度（设计文档 5.148）。
- 会写文件的新 Git 操作，在备份之前先调用 `Git::spare`，说明会写哪些文件，否则 Git 会默默盖掉被忽略的 `.env`。同时在 `tests/spare.rs` 加一条。
- 改写项目里已有的文件只用 `Git::write_file`，不要用 `tokio::fs::write`：它先清空再写，硬盘满了原文就没了。

错误码：先在 `crates/domain/src/codes/` 登记（按首位数字分文件），再在三份译文里加 `error.<名称>`，否则测试失败。

## 改了什么就检查什么

1.0.0 也严格读取现有的 `MoreOfTask`，任务命令的显示和输出写进次级目录下独立的 `<任务 id>.commands.json`，见设计文档 5.146。

| 改动 | 同时检查 |
| --- | --- |
| 功能、命令、安装 | Wiki 里对应的页、`docs/CHANGELOG.md`；首页提到的再改 `README.md` |
| 模块、数据结构、界面规则 | `docs/DESIGN.md` |
| 接口、错误码 | `docs/api/openapi.json`、`docs/API.md`、`web/src/api/` 里对应的类型文件、三份译文 |
| 提供商、模型默认值 | `crates/engine/src/ai/catalog.rs`、Wiki 的 `Reference-AI`。目录中的私人条目不写入使用说明 |
| 查询余额的服务商 | 先核对官方接口；`ai/catalog.rs` 的 `balance`、`ai/balance.rs`、Wiki 的 `Reference-AI` |
| 模型价格 | 先核对官方页面；`domain/prices.rs` 的表和 `PRICES_CHECKED`、Wiki 的 `Reference-AI` 里的日期；发布前检查一次 |
| 智能体的接入 | 核对接入对象的现行文档、`crates/engine/tests/agents` 的替身、`docs/DESIGN.md` 对应功能和 Wiki 的 `Reference-Agents`。升级 Claude Code 或 Codex 后，用本机假模型运行 `cargo test -p owo-git-engine --test real_copies -- --ignored` |
| 工具调用、MCP、ChatGPT 登录 | 先核对现行文档；`docs/DESIGN.md` 5.44 到 5.46、ADR-0026、ADR-0027；替身在 `crates/engine/tests/agents`（`mcp`、`openai`） |
| 外部智能体的许可、额度保留、互看对话 | `docs/DESIGN.md` 5.140 到 5.142、Wiki 的 `Reference-Agents`、`skills/work-with-owo-git-agent`。引擎测试在 `crates/engine/tests/`，看 `read_consent.rs`、`reserves.rs`、`shared_talks.rs` 和 `talk_consent.rs` |
| API 或本地模型派任务 | `docs/DESIGN.md` 5.144、`docs/API.md`、`docs/api/openapi.json`、`web/src/api/taskModels.ts`、`web/src/api/taskTypes.ts`、`skills/work-with-owo-git-agent` |
| 看板的标记和限制、给智能体的工具、预演的提示、任务的规则 | 给使用者的技能包 `skills/work-with-owo-git-agent`：说法要和程序一致，写英文，不写所有者的个人习惯；`docs/DESIGN.md` 5.14、5.39 到 5.41、5.49 |
| MCP 目录的格式、能添加哪几种 | 先用普通的词查一次真的目录（不登录、不下载）；`crates/engine/src/mcp/entry.rs`、`crates/domain/src/mcp_market`；两份替身 `crates/engine/tests/common/directory.rs`、`web/e2e/directory.ts`；`docs/DESIGN.md` 5.120、Wiki 的 `Reference-AI` |
| 支持的 agent、skill 开关 | `skills/agents.rs`、`docs/DESIGN.md` 5.11；先核对该 agent 的现行文档 |
| 看板的规则、对话记录的格式、读取哪些计划文件 | `docs/DESIGN.md` 5.14、ADR-0011、ADR-0021、三种语言的 `board_help.*` 和 `tour.*`、`lib/boardMarks.ts` 的用法说明；改阈值或词表后用真实对话核对一次误报 |
| 版本、代号 | 版本以 `Cargo.toml` 为准，代号以 `domain/release.rs` 的 `CODE_NAME` 为准，运行 `scripts/check_versions.py` |
| 更新、安装、发布的压缩包 | `crates/app/tests/update.rs`（真的替换一次）、`scripts/windows/no-consoles.ps1`（只在 CI 的 Windows 上运行）、`domain/release.rs` 与 `release.yml` 的文件名、`docs/DESIGN.md` 5.37、ADR-0022 |
| Windows 单文件安装程序 | `scripts/windows/setup.iss`、`scripts/check_versions.py`、Windows CI 的安装和卸载、`website/scripts/site.test.mjs`、两份 README、`docs/DESIGN.md` 5.147、ADR-0083。Inno Setup 版本或许可有变时更新 `docs/THIRD_PARTY.md` |
| `clear-glass-ui` 有更新 | `web/src/glass/styles`、`scripts/check_ui.py`（规范里脚本的副本） |
| `ui-ux-design` 有更新 | `web/src/classic/styles/tokens.css`、`scripts/check_classic.py` |
| 标志 `web/public/icon.svg` | 重新生成 `crates/app/assets` 的 256 和 512 像素 PNG |
| 窗口的地址或浏览器列表（`window.rs`） | 菜单条目的 `StartupWMClass` 必须和窗口标识一致，见 `docs/DESIGN.md` 5.29 |
| 窗口外壳 `desktop/` | `web/e2e/shell.spec.ts`；`desktop/scripts/test.sh`，它在看不见的屏幕上跑 `web/e2e/electron.spec.ts` |
| Electron 的版本 | 先读它的不兼容变化；`docs/THIRD_PARTY.md`、`desktop/package.json`；重跑 `electron.spec` |
| 可预览的格式 | `lib/formats.ts`、`lib/fileIcon.ts`、声音和影片还有 `domain/media.rs`（由测试比对）、Wiki 的 `Reference-Files-and-Preview`、`docs/DESIGN.md` 5.13 |
| GitHub 的接口 | 先核对现行文档；`e2e/hub.ts`、`tests/hosting.rs` 和 `tests/publishing.rs` 的替身要跟着改；`docs/DESIGN.md` 5.17 |
| 操作的流程、新的视图 | 看一遍引导短片里对应的那一章：场景是另外摆的，流程变了它不会报错。`logic/chapters.ts` 的 `EXPLAINED`、`features/guide/film/scenes`、三份译文的 `film.*`、`docs/DESIGN.md` 5.121 |
| 支持的包管理器、锁文件的格式 | 先核对现行格式；`domain/packages`、`engine/packages`、`tests/packages.rs` 和 `tests/packages_more.rs` 的样例、`lib/packages.ts` 的 `LIMITS`；Wiki 的 `Reference-Git`、`docs/DESIGN.md` 5.90 |
| Mermaid、Temml 的版本 | 先看安全公告；`figures.test`、`figures.spec`，并看一遍截图；`docs/THIRD_PARTY.md`、ADR-0053 里的体积 |
| 界面的样子、看板的列名、工位的角色 | 网站的截图和录像（`website/public/shots`）、`website/texts` 里的叫法；做法见 `docs/guides/website.md` |
| 任何依赖的增减和升级 | 运行 `scripts/third_party.py`，更新“关于”页的清单 |
| 随程序分发的第三方内容 | `docs/THIRD_PARTY.md`；许可要能放进 AGPL-3.0 的程序：MIT、Apache-2.0、BSD、ISC、MPL-2.0 可以，GPL-2.0-only 和不可商用的不行（ADR-0081）。许可本身变了，`LICENSE`、`NOTICE`、README、`about.license_*`、`edition.*` 一起改 |
| 重大取舍 | 新增 `docs/adr/` |
| 新的待办、做完的待办 | `docs/TODO.md`；需要方案的写进 `docs/plans/`。看板会读取这两处，不要另外再记一份 |
| 目录、命令、约定 | 本文件 |

README 有中文（`README.md`）和英文（`README.en.md`）两份，一起改；只写它是什么、独家功能、安装、上手和许可，各不超过 150 行（所有者 2026-12-28 定）；细节写进公开的 [Wiki](https://github.com/OwOTeam/OwO-Git-Agent/wiki)。操作步骤写在按主题分的页，规则、表格和限制写在 `Reference-*`，中文是 `….zh`，中英一起改。Wiki 是单独的仓库（`….wiki.git`），推送就是公开，先得到同意；跟着版本一起发，不提前写还没发布的功能。

完成时说明更新了哪些文档；没有更新要说明原因。已发布的变更记录和已采纳的 ADR 不改写。

## 发布

推送和远程 CI 要省着用：所有对话都合并、本机检查通过后，再统一推送一次。细节见技能的 [release.md](.claude/skills/owo-git-agent/docs/release.md)。

1. 将 `[Unreleased]` 的内容整理进 `[版本号] - 日期`。已有同版本段落时合并内容，只保留一个版本标题。发布草稿和程序内的更新说明都按该版本号取内容，各处版本号须一致，格式为三个数字段。
2. `scripts/check.sh` 全部通过。
3. 用户同意后推送 `main`，等这个提交的 CI 通过，再在同一个提交上打标签 `v版本号` 并推送。`release.yml` 不重复检查，直接为 Linux 和 Windows 构建，生成带校验和的草稿。
4. 用户在自己的电脑上运行 `scripts/sign_release.sh v版本号`，给草稿里的压缩包签名。没有签名的版本只会提醒，不能自动安装。私钥和口令只属于用户，不读取、不要求发到对话里。
5. 由人检查草稿后发布。
