# OwO Git Agent 设计

权威设计。需求来自 2026-12-23 的需求分析对话，以及 2026-12-24 的立项要求和“两套界面、三个系统”的追加要求。结构参照 IEEE 1016 和 ISO/IEC/IEEE 42010、29148，不宣称符合性认证。

## 1. 定位

所有者自己每天用的 Git 客户端，替代 Sublime Merge 免费版。衡量标准是能否解决下面四个日常问题，不追求和市面产品的差异化：

1. 晚上太亮，不能切换主题。
2. 项目横排在顶部，难找。
3. 误关项目没有确认。
4. 冲突时不知道该 merge 还是 rebase，也得不到帮助。

前期分析里的“上游影响分析”是后续方向，不在 0.1.0 内。

采纳的原则：关注点分离、依赖单向、模块化可插拔、幂等可重入、可复现、失败隔离、可观测、安全优先、最小权限、单一事实来源。

## 2. 平台与档位

| 项 | 选择 |
| --- | --- |
| 语言 | Rust 1.100.1（edition 2024）、TypeScript 7、React 19 |
| 平台 | Linux（已测试）；Windows、macOS（编译检查通过，未实际运行） |
| 依赖的程序 | Git ≥ 2.45；独立窗口需要 Chromium 系浏览器 |
| 编码与换行 | UTF-8、LF |
| 档位 | B。只有一个开发者，所以有几处差异，见 `CLAUDE.md` |

## 3. 需求

### 功能

| 编号 | 需求 | 实现 | 测试 |
| --- | --- | --- | --- |
| FR-1 | 侧边栏分组、置顶、筛选、快速切换 | `logic/projects.ts`、`lib/filter.ts` | `projects.spec`、`lib.test` |
| FR-2 | 扫描文件夹、导入 Sublime Merge | `store/scan.rs`、`store/sublime.rs` | `daily.rs`、`projects.spec` |
| FR-3 | 移除前确认，可撤销，不删文件 | `logic/projects.ts`、`store/registry.rs` | `projects.spec`、`daily.rs` |
| FR-4 | 所有项目的状态一览 | `Workspace::summaries` | `daily.rs` |
| FR-5 | 后台 fetch，从不自动 pull | `workspace/fetching.rs` | 单元测试、`daily.rs` |
| FR-6 | 按文件或按段暂存、提交、放弃 | `git/change.rs`、`logic/changes.ts` | `daily.rs`、`work.spec` |
| FR-7 | 历史图、搜索、提交详情 | `git/inspect.rs`、`lib/graph.ts` | `lib.test`、`work.spec` |
| FR-8 | 分支、储藏、拉取、推送 | `git/branch.rs`、`git/sync.rs` | `daily.rs`、`work.spec` |
| FR-9 | 预演 merge 与 rebase 并推荐 | `git/integrate.rs`、`domain/advice.rs` | `integrate.rs`、`advice.rs` |
| FR-10 | 说明并解决冲突 | `git/conflict.rs`、`logic/conflicts.ts` | `integrate.rs`、`work.spec` |
| FR-11 | 操作前备份，可恢复 | `git/backup.rs` | `integrate.rs`、`daily.rs` |
| FR-12 | Claude、OpenAI、DeepSeek、本地模型 | `engine/ai` | `models.rs`（模拟服务器） |
| FR-13 | AI 写提交说明、建议冲突、解释取舍、问答 | `workspace/assistant.rs`、`domain/prompt.rs` | `models.rs`、`work.spec` |
| FR-14 | 浅色、深色、跟随系统；动效可关 | `lib/appearance.ts`、`public/theme-init.js` | `look.spec` |
| FR-15 | 中文、英文、德文 | `src/i18n` | `i18n.test`、`look.spec` |
| FR-16 | 独立窗口、浏览器、无界面 | `app/launch.rs`、`app/window.rs` | 隔离环境手动验证 |
| FR-17 | 两套界面并存，功能相同，可切换 | `interfaces.ts`、`classic/`、`glass/` | 所有浏览器测试对两套各跑一遍 |
| FR-18 | 三个系统上安装、加入菜单、卸载 | `app/install/` | 单元测试；Linux 手动；其余靠 CI |
| FR-19 | 自动找项目 logo，多个设计时询问；文件显示离线语言图标 | `domain/logo.rs`、`workspace/logo.rs`、`lib/fileIcon.ts` | `logo.rs`、`marks.test`、`trust.spec` |
| FR-20 | 提交和标签显示签名状态，有效的为绿色 Verified | `domain/signature.rs`、`git/signature.rs`、`lib/signature.ts` | `signing.rs`、`marks.test`、`trust.spec` |
| FR-21 | 标签的列出、创建、签名、删除、推送；未签名时先提醒 | `git/tag.rs`、`logic/tags.ts` | `signing.rs`、`trust.spec` |
| FR-22 | 管理 GPG 密钥，设为默认签名，登录 GitHub 后上传公钥 | `gpg.rs`、`github/`、`workspace/signing.rs`、`workspace/github.rs` | `signing.rs`（模拟 GitHub）、`trust.spec` |
| FR-23 | 发现各 agent 的 skills，按全局或项目开关，显示开发者、用途、用法、触发方式 | `domain/skill.rs`、`engine/skills/` | `skills.rs`、`trust.spec` |
| FR-24 | 搜索 skills.sh，看过内容后安装 | `skills/market.rs` | `skills.rs`（模拟目录）、`trust.spec` |
| FR-25 | 在差异里直接修改未提交的内容，可撤销 | `domain/edit.rs`、`Git::edit_lines`、`logic/editing.ts`、`features/LineEditor` | `edit.rs`、`files.rs`、`files.spec` |
| FR-26 | Markdown 预览，标出改动，可切换原始代码 | `lib/markdown.ts`、`lib/align.ts`、`lib/words.ts` | `files.test`、`files.spec` |
| FR-27 | 图片、音频、视频、PDF 预览；图片和 PDF 可对比 | `git/content.rs`、`lib/formats.ts`、`lib/pdf.ts`、`features/preview` | `files.rs`、`files.spec` |
| FR-28 | draw.io 图按图形对比，并用文字列出改动 | `lib/drawio` | `files.test`、`files.spec` |

### 质量

按 ISO/IEC 25010 的特性归类。数字测于 2026-12-24，20 线程桌面机，11 个真实仓库。

| 编号 | 特性 | 要求 | 现状 |
| --- | --- | --- | --- |
| NFR-1 | 性能效率：时间 | 启动 ≤ 1 秒；11 个仓库的状态 ≤ 500 毫秒；预演 ≤ 1 秒 | 18 毫秒；35 毫秒；40 到 92 毫秒（均为一侧没有新提交的情况） |
| NFR-2 | 性能效率：资源 | 服务内存 ≤ 100 MB | 21 MB |
| NFR-3 | 可靠性：容错、可恢复 | 查看不改变仓库；改动可撤回；关窗口或断线不中断、不重复 Git 操作 | 有自动测试；真实仓库前后比对一致 |
| NFR-4 | 信息安全：保密、真实性 | 只有本机已登录的窗口能访问；密钥不出现在接口和日志里 | 有自动测试 |
| NFR-5 | 交互能力：可访问 | WCAG 2.2 AA；320 到 1920px 不横向溢出；200% 字号可用；能只用键盘 | 自动检查通过；没有做读屏软件人工测试 |
| NFR-6 | 可维护性：模块化、易测试 | 依赖方向、文件不超过 400 行、契约与代码一致 | `check_layers.py`、`contract.rs` 每次检查 |
| NFR-7 | 灵活性：可安装、可适应 | 三个系统一条命令安装，不要管理员权限 | Linux 已验证 |
| NFR-8 | 兼容性：互操作 | Git 的钩子、凭据、签名和命令行表现一致 | 由调用 `git` 保证（ADR-0002） |

## 4. 结构

```
 界面 glass/ ─┐
              ├─► features/ ─► logic/ ─► api/、lib/ ─ HTTP ─┐
 界面 classic/┘   共用面板     共用行为        / NDJSON     │
 命令行 ────────────────────────────────────────────────────┤
                                                            ▼
 crates/app      接口、访问控制、日志、安装、内嵌界面、启动窗口
      │
      ▼
 crates/engine   workspace（用例） → git、store、ai；gpg、github、skills
      │                               │     │     └─ 模型提供商
      ▼                               │     └─ 配置文件、系统密钥环
 crates/domain   纯规则               └─ git 进程
```

依赖只能向下，由 `scripts/check_layers.py` 检查：

- `domain` 没有 IO，也不知道 JSON、HTTP，所以规则只用字符串就能测试。
- `glass` 和 `classic` 互不引用；`logic` 不引用任何一套界面，也不含文字以外的显示方式。
- `features` 是只写一次的面板，使用 `logic` 和 `parts`，不引用任何一套界面；外观来自各界面实现的 `Kit`。界面也可以直接使用 `logic`。
- `parts` 是没有行为的小部件，不引用 `logic`。
- 支持一个新的 agent = 在 `skills/agents.rs` 加一行。
- 加一套界面 = 加一个文件夹，再在 `interfaces.ts` 加一行。加一家模型 = 在 `ai/catalog.rs` 加一行。

## 5. 关键机制

### 5.1 预演（FR-9）

1. `git merge-tree --write-tree` 在内存里合并，得到冲突文件。
2. 列出 rebase 会重放的提交（去掉合并提交和对方已有的改动），逐个用 `merge-tree --merge-base` 叠加，停在第一个冲突处。之后的结果取决于如何解决，所以不再猜。最多预演 200 个提交。
3. 产生的对象写进临时文件夹，用完即删，不会让仓库变大。
4. `domain/advice.rs` 按固定顺序判断，第一条符合的生效。保护已共享历史的规则排在方便性之前：

| 顺序 | 情况 | 建议 |
| --- | --- | --- |
| 1 | 对方没有新提交 | 无需操作 |
| 2 | 没有共同起点 | merge |
| 3 | 自己没有新提交 | 快进 |
| 4 | 自己的提交已在远程上 | merge |
| 5 | 自己这边有合并提交 | merge |
| 6 | 提交太多，未预演 | merge |
| 7 | 只有一种方式有冲突 | 另一种 |
| 8 | 两种都有冲突 | merge（只解决一次） |
| 9 | 都没有冲突，在主干上合入别的分支 | merge |
| 10 | 都没有冲突，其他情况 | rebase |

AI 只负责解释，不能改变结论。两边都改过的文件会单独列出，因为没有冲突也可能合错。

### 5.2 冲突（FR-10）

- 以工作区里的文件为准，解析冲突标记；共同祖先用 `git merge-file --zdiff3` 另外生成，再按内容对应。
- 两边用角色描述（`SideRole`），界面标为 A 和 B。
- 保存时比对文件指纹，文件被别处改过就拒绝；仍有标记也拒绝。
- AI 建议里“用 A / 用 B / 两者”的文字取自文件，不取自模型；自定义文字会还原被遮盖的机密，并统一换行符。

### 5.3 安全网（FR-11）

备份是 `refs/owo-backup/<毫秒时间>/<操作>/<分支>`，保留最近 100 个。恢复用 `git reset --keep`，不会覆盖未提交的改动，恢复前先再备份一次。放弃改动前用 `git stash create` 保存；未跟踪的文件移到 `.git/owo-trash/`，不会自动清理。

### 5.4 并发

- 每个仓库一把写锁，另有一把远程锁，卡住的服务器不会挡住提交。
- 写请求在独立任务里执行，窗口关闭不影响。
- 后台获取失败后等待时间翻倍，最长一天。

### 5.5 发给模型的内容

依次经过：项目许可（`AiPolicy`）→ 去掉敏感文件 → 遮盖令牌 → 按长度截断并注明。是否“本地”由地址决定，不由提供商名称决定。仓库内容在提示词里标为数据；模型没有工具，提示词注入最多影响建议文字。

模型的回复由 `ai/reply.rs` 按 schema 解析，再由 `domain/prompt.rs` 对照文件核对。

### 5.6 服务的启动和停止

- `open` 先问端口上有没有服务；没有就另起一个独立进程，等它能回答再打开窗口。
- 停止时先不接新请求，再等进行中的 Git 操作，最长 60 秒，然后写完日志退出。
- 端口被别的程序占用时报错退出，不换端口：换了以后已打开的窗口会找不到服务。

### 5.7 接口约定（ADR-0007）

错误码分段、统一错误结构、`Idempotency-Key`、游标分页、UTC 时间，写在 [API.md](API.md)。界面发出的每个改动都带键，连接中断时自动重发一次。

### 5.8 日志

每个请求有编号，错误里显示同一个编号。日志每天一个 JSONL 文件，保留 7 个，记录：请求结果和用时、每条 Git 命令的名称和用时、模型的名称、用时和错误码、对 GitHub 和 skills.sh 的请求的状态码和用时。不记录：API 密钥、GitHub 令牌、GPG 密钥和口令、提交说明、代码、提示词、完整的命令参数。令牌一项由 `api.spec` 检查。查看类请求每几秒一次，只在 `debug` 级别记录。

没有指标和链路追踪：只有一个进程、一个用户，日志已经够用。

### 5.9 签名（FR-20 到 FR-22）

- 有没有签名从对象内容判断，不看 `%G?`：没有配置信任列表时，Git 会把 SSH 签名也报成“没有”。
- 签名在列表显示之后才检查，分 4 路并行。显示顺序：内容损坏或密钥吊销 → GitHub 的结论 → 本机的结论。只向 GitHub 询问有签名的对象，Verified 的结论在内存里记住。
- 推送未签名的标签由服务端拦下（`tag_unsigned`），界面确认后才带 `allow_unsigned` 重发，所以两套界面和其他调用者都绕不过提醒。
- 已推送的标签不再提供“签名”，因为那会换成另一个对象。
- 私钥和口令不经过本程序：密钥由 GnuPG 保存，口令由它自己的窗口询问。
- 项目自己的 Git 设置优先于全局设置。这时提交框会说明，并可单独为该项目开启。
- 登录 GitHub 借用 `gh`（ADR-0008），只多要 `write:gpg_key` 一项权限；也可以使用令牌，保存在密钥环。

### 5.10 图标（FR-19）

只看已跟踪的文件，按文件名打分。同一设计的不同尺寸和深浅版本算一个；剩下多个设计时才询问，“以后再说”到下次启动前有效。图片只能从项目文件夹内读取，不跟随指向外部的链接，上限 1 MB。语言图标来自 `material-icon-theme`（MIT），打包进程序。

### 5.11 Skills（FR-23、FR-24）

| agent | 全局开关 | 项目开关 | 写入的文件 |
| --- | --- | --- | --- |
| Claude Code | 有 | 有 | `~/.claude/settings.json`；项目写 `.claude/settings.local.json` |
| Codex | 有 | 官方没有 | `~/.codex/config.toml` |
| GitHub Copilot CLI | 有 | 只能关，不能单独开 | `~/.copilot/settings.json`、`.github/copilot/settings.json` |
| Gemini CLI | 有 | 只能关，不能单独开 | `~/.gemini/settings.json`、`.gemini/settings.json` |
| Grok | 有 | 官方没有 | `~/.grok/config.toml` |
| Cursor、OpenCode | 不提供 | 不提供 | Cursor 没有公开的开关；OpenCode 的文件带注释，改写会丢失 |

依据是 2026-12-24 查阅的官方文档和源码，对应表在 `skills/agents.rs`。

- 这些文件属于用户：只改一个条目，其余内容、顺序和权限不变；读不懂的文件不写。
- 安装前显示全部文件、指令和各家扫描结论。内容在查看后有变化就拒绝安装（`skill_changed`）；不覆盖同名文件夹，不运行任何脚本，也不设可执行权限。
- skills.sh 的搜索和下载接口没有列入它的公开文档，可能变化（ADR-0009）。

### 5.12 就地编辑（FR-25）

- 请求里带着用户看到的旧行、新行和起始行号。旧行和文件里的不一致就拒绝（`file_changed`），所以不会覆盖别处的修改；撤销就是把新旧两组对调再发一次。
- 只替换真正变化的行，其余字节不动：保留 CRLF、混合换行和结尾没有换行的情况。不是 UTF-8 的文件不能编辑。
- 编辑期间差异保持不动，后台刷新不会打断输入。没保存的内容在切换文件和视图时保留，关闭窗口后丢失。
- 已暂存的一侧只有在工作区内容相同时才能编辑；保存后的修改是未暂存的，界面会说明。
- 不跟随符号链接，否则会改到项目外面的文件。

### 5.13 预览和对比（FR-26 到 FR-28）

选型和安全规则见 ADR-0010。差异带有 `version`，任何一侧变化它就变，预览据此决定是否重新读取。

| 内容 | 怎样对比 |
| --- | --- |
| Markdown | 按段落、列表项和表格对齐，成对的段落再标出不同的词（中文也按词） |
| 图片、SVG | 并排、滑动、差异（相同处为黑色） |
| draw.io | 按图形编号比较文字、位置、大小、样式、连接、走线、分组。只是滚动过画布或重新保存，不算改动。前后两张图使用同一个画框 |
| PDF | 把每一页画成小图求指纹再对齐，所以中间插入一页不会让后面全部显示为有变化。最多比较 200 页 |
| 音频、视频 | 只能分别播放，不做对比 |

## 6. 数据

JSON 文件，结构都是 `{ "schema_version": 1, "content": … }`，先写临时文件再改名。文件损坏、版本更新或含有不认识的字段时报错并保持原样，不会用默认值覆盖。以后改结构时提高版本号，读取时把旧版本转换成新版本。

| 文件 | 内容 |
| --- | --- |
| `projects.json` | 项目：id（路径的指纹）、路径、名称、分组、置顶、AI 许可、logo 的选择 |
| `settings.json` | 界面、主题、动效、语言、提交说明语言、获取间隔、默认提供商 |
| `providers.json` | 每个提供商的地址和模型 |
| `keys.json` | 仅在没有系统密钥环时使用，只有本人可读；包括 GitHub 令牌 |
| `token` | 登录令牌，只有本人可读 |
| `logs/*.jsonl` | 日志 |

## 7. 界面规则

### 7.1 两套共同的

- 两套规范分开用，不混搭。尺寸、颜色、动效各有自己的变量，样式只使用变量。
- 状态除颜色外都有文字或图标。会丢东西的操作：确认框默认聚焦“取消”，说明什么会保留，并给出撤销或备份。
- 签名、标签和 skills 的面板写在 `web/src/features`，只写一次；两套界面各自提供按钮、标签和卡片（`parts/kit.tsx` 的 `Kit`）。
- 未签名在列表里不显示，在详情里写明；有问题的签名在列表里就显示。
- 预览和就地编辑写在 `web/src/features`，布局只有一份，颜色和尺寸由两套界面各自的 `preview.css` 提供。图和 PDF 在深色主题下也是白纸，和打印出来一致。
- 每个视图都有加载、空、错误三种状态。错误显示能看懂的一句话，Git 原文放在“详细信息”里。
- 历史行高 3rem，历史线和文字一起放大。
- 主题、动效、透明度由 `appearance.ts` 写成三个属性，系统设置变化时立即生效。

### 7.2 玻璃界面

规则来自 `clear-glass-ui`（2026-12-24 的版本），主要参照苹果《人机界面指南》。

- **结构**：左边选，右边看。小于 1024px 只显示一边，左上角返回；小于 650px 视图切换移到底部。设置、添加项目从顶部拉下。
- **玻璃**只给边栏、工具栏、浮条、菜单和面板。内容不透明。
- **颜色按预算花**：选中用中性色；蓝色实底只有一个主按钮；橙色是要处理的事；红色是出错和删除；青色只给 AI 推断；绿色只有一处，就是签名的 Verified（所有者指定，和 GitHub 一致）。鲜艳颜色在截图里最多占 3.7%，上限 5%。
- **标签**是小圆角，不能点；胶囊才能点。一行最多两个标签，领先、落后、改动数量是普通数字。
- **冲突两侧**不用颜色区分：A 是实心圆，B 是空心圆。
- **差异**的红绿底色压得很淡，同时有 `+`、`-`。
- **来源**：程序算出来的标“=”，用灰底；AI 写的标“≈”，用青底并写明要核对。不用星芒图标和紫色。
- `scripts/check_ui.py` 检查对比度的下限、颜色的上限、写死的数值和玻璃的位置。它是规范里脚本的副本。

有意和《人机界面指南》不同的地方：

| 指南 | 这里 | 原因 |
| --- | --- | --- |
| 能撤销的操作不必确认 | 移除项目既确认又能撤销 | 所有者明确要求 |
| 应用不自带外观设置 | 提供浅色、深色、跟随系统 | 所有者的第一个需求 |
| 次要文字对比度较低 | 5.5:1 以上 | 避免看不清的灰字 |
| 使用 SF 字体 | 用系统自带字体 | 许可不允许随产品分发 |

和 `clear-glass-ui` 不同的一处：规范不用绿色表示正常，这里的签名 Verified 用绿色，因为所有者要求和 GitHub 一样明显。浅底深字，对比度浅色 5.8:1、深色 6.9:1，不用于其他地方。

### 7.3 经典界面

规则来自 `ui-ux-design` 和 `owo-frontend-ui-release`。

- 蓝白配色，深色用带蓝调的深底。蓝色表示主要操作和选中；绿、红、橙留给 Git 状态；紫色只用于 AI 产生的内容；冲突两侧固定用蓝色 A 和橙色 B。
- 变量沿用 OwO 的名称，间距以 8 为基数，圆角 8、12、16，动效 300 毫秒。
- 侧边栏 280px，可收成 60px 的窄条；小于 860px 变成抽屉，小于 760px 单列，小于 650px 视图切换移到底部。

## 8. 路线图

1. 用真实账号验证三家模型；在 Windows 和 macOS 上实际运行。
2. Tauri 桌面外壳：托盘、通知、全局快捷键。
3. AI 工具调用：可以提出具体操作，由用户逐个确认。
4. 上游影响分析：上游的新提交影响了我用到的哪些部分。

## 9. 已知限制

- Windows 和 macOS 的程序没有签名，首次打开时系统可能提示来源不明。
- 单个文件的差异最多显示 6000 行；没有语法高亮和行内差异。
- 不支持交互式 rebase、子模块管理、cherry-pick 和 revert 的发起（进行中的可以继续或中止）。
- 就地编辑没有语法高亮和补全，适合改几行，不代替编辑器。
- Git LFS 保存的文件不能预览，只提示它在 LFS 里。
- 不支持 Word、Excel、Mermaid、Excalidraw 和 HTML 的预览。视频和音频能否播放取决于浏览器的解码器。
- SSH 密钥有口令时要先 `ssh-add`；程序不会弹出口令输入框。
- 路径不是 UTF-8 的文件无法操作。
- 只管理 GPG 密钥。SSH 和 X.509 签名能识别和显示，但不能在这里设置。
- GitHub 的结论只支持 github.com，不支持 GitHub Enterprise 和 SSH 主机别名。
- 插件带来的 skills 不显示；已安装的 skill 可以关闭，不能在这里删除。

## 10. 变更影响

| 改动 | 必须连带检查 |
| --- | --- |
| 接口或请求字段 | `docs/api/openapi.json`、`web/src/api/types.ts`、`API.md` |
| 错误码 | `codes/`、三份译文 |
| 保存的数据 | 版本号和转换、`openapi.json`、`types.ts` |
| `logic/` 返回的内容 | 两套界面 |
| 某一套界面增加操作 | 另一套也要有；测试对两套都跑 |
| 版本号 | `Cargo.toml` 为准，`check_versions.py` 列出其余位置 |
