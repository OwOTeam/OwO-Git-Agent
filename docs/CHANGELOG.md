# 变更记录

## [Unreleased]

- Windows 上刚装完就卸载时，文件暂时被占用会多等一会儿，不马上报失败。
- “任务”并入看板，派发和验收都在任务子页。看板和任务旁会显示等你处理的件数。
- “问 AI”在模型按钮旁显示对话占用量，点开可看明细或填写上限。快满时可直接开新对话，历史清单也会显示读数。
- **Windows 双击就能安装**：下载 `…-windows-setup.exe`，双击，装好自动打开，不用命令行，也能从系统的“已安装的应用”里卸载。电脑上没有 Git 时，提示里可以直接打开下载页。压缩包照旧提供。安装程序还没有代码签名，SmartScreen 会提醒。
- GitHub 首页能看到 README 的所有语言：先显示和界面同语言的那份，可以在栏头切换，会按项目记住；README 里指向其他语言的链接也在这里直接切换。
- 任务里的命令照真正运行的样子显示，批准时同时写出外壳和全部启动参数；没运行成的命令能点开看输出，密钥先遮盖。
- 智能体读看板时默认只给没做完的，每张卡片一行，要更多再翻页或只看一张，不再一次倒出几万字。“设置 → MCP”里说明 `codex exec` 怎样申请 Git 命令。
- 对话的平铺视图也能按“等我回答 / 失败”筛选，等你的排在最前；“未确认”的提问说明了原因。
- 确认窗口还开着时，后面的按钮不再转圈；中止合并时，真有解决过的冲突才提醒会丢失。
- 系统的密钥环暂时没有回答时，写“暂时读不到密钥，再试一次”，不再说缺密钥或已退出登录，也不会换掉原来的密钥；密钥环重启以后会自己重新连上。
- 任务里用键盘停在“批准 / 拒绝”上以后，往上翻去看前面的内容，不会再被拉回来。
- 自己下载新版覆盖安装时，旧的服务还没收完尾，新的会等它，不再报“服务没能按时启动”；只用浏览器时，装完服务也一定在。
- 升级三个有安全公告的依赖：Linux 上和密钥环通信的 `zbus`（RUSTSEC-2026-0740），以及打包窗口用的 `minimatch`（GHSA-p9q2-3w37-w9wr）和 `glob`（GHSA-ph72-6qx5-m2gq）。
- 设置里还能往下滚时，下沿有渐隐；许可页的选项说法统一。

## [1.0.0] - 2026-12-28

代号 **Big Bang**，第一个公开版本。OwO! Git Agent 是在自己电脑上运行的 Git 客户端：一处管理所有项目，动手之前先看结果，也可以让 AI、Claude Code 和 Codex 帮忙。[安装方法](https://github.com/OwOTeam/OwO-Git-Agent#安装)。

*An English summary is at the end.*

### 项目和文件

- 侧边栏管理所有项目：分组、置顶、筛选、图标，`Ctrl+K` 快速切换，每个项目标出待处理状态以及公开/私有和归属。支持选择或扫描文件夹、拖入窗口、导入 Sublime Merge 列表；已在列表里的会提醒并可直接打开，移除需确认且可撤销，不删磁盘文件。批量添加时按文件夹分组并显示已选数量，添加时就能选智能体能不能读这个项目。快速切换也能找到工作目录和子模块。
- 接管没有 Git 的文件夹：先说明影响，同意后才执行 `git init`，不改动原有文件。接着建议忽略规则，检查密钥后由你提交。
- 文件树标出改动并可显示被忽略的文件，点开即可带语法高亮查看和编辑，所有显示命令的地方也有颜色，也能在项目文件夹里打开终端，用哪个程序可以在“设置 → 通用”里选（PowerShell 7、Windows PowerShell、cmd、Git Bash，或 bash、zsh、fish），新开时也能临时换一个。写提交说明、Issue、任务和 Wiki 时，围起来的代码和行内命令也有颜色，看板卡片和工位里的对话一样。
- 查看文件（含 Markdown、Word、PowerPoint、表格和压缩包）、差异、比较、文件历史、Wiki、GitHub 首页 README 和 CI 日志时，按 `Ctrl+F`（macOS `⌘F`）或点放大镜按钮就能查找并高亮全部匹配；代码编辑器直接打开自己的查找栏，看板和终端快捷键不变。内容还在读取时按的也算数。
- 占用空间：查看项目和各文件夹占多少磁盘、哪些能重新生成，同时列出同一仓库的其他工作目录。
- 依赖包：只读清单和锁文件，不联网也不运行包管理器，分开列出直接依赖和间接依赖、版本、许可与安装脚本提示。支持 npm、pnpm、Yarn、Cargo、Go 和 Dart / Flutter。

### 日常的 Git

- 查看、暂存（可按段，分得清哪些行已暂存）、提交、修改上一次提交、放弃改动；双击差异里的一行即可直接修改。文件列表都能在平铺与文件夹视图间切换，超过 8 个可以搜索；文件夹和找到的文件支持一起暂存、取消暂存。
- 历史图、搜索、文件历史、逐行作者和贡献者统计，标出提交总数和人数；当前分支始终排在最前面。
- 分支、标签、收起改动、获取、拉取、推送，以及摘取、撤销、移回、整理未推送的提交和操作记录。可以任选两次提交比较。
- 获取、拉取、推送、新建 GitHub 仓库后首次推送、推送标签、下载 Wiki 和更新子模块都会显示进度卡片，写明步骤、速度和预计剩余时间，支持缩小和停止。同时更新多个子模块时会显示正在处理第几个，中途断线会先确认服务器是否收到。没有远程仓库或还没推送过时，做不了的按钮是灰的并写明原因；获取多个项目时跳过没有远程仓库的。
- 标签列表标出每个标签与服务器是否一致，支持勾选要推送和取回的标签。也可管理远程仓库和远程分支，或把项目关联到 GitHub 上已有的仓库。
- 工作目录（worktree）：在多个文件夹同时打开同一仓库的不同分支，支持新建、切换、锁定和删除，删除前列出会丢失的内容。
- 子模块：显示应停与实停的提交及增减提交数，支持下载、更新、添加、移除、改地址或作为项目打开，联网前先说明目标服务器。
- 签名和忽略规则：选择或创建 GPG 密钥，有效签名显示 Verified，未签名标签先提醒；登录或退出 GitHub。忽略规则一处查看编辑，文件多时可以搜索或按文件夹看，保存前说明影响范围，也能查明文件被忽略的原因。

### 动手之前先看结果

- 会改动仓库的操作先在副本里试一遍，画出前后对比，写明变化的文件、冲突和会丢失的提交，每个文件都能点开看差异，同意后才执行。决定期间项目发生变动会重新试一遍再问。只差换行符的文件不会被当成改过。
- 合并前同时预演 merge 和 rebase，给出推荐和理由。
- 冲突界面用“你的提交 / 目标分支”说明两边，不用 ours / theirs，可逐处选择或编辑，随时中止。完成前会提醒还有哪些结果没暂存，中止后写明留下了什么。
- 有风险的操作前自动备份并可恢复，包括强制推送和清理远程分支之前。恢复前能逐个文件看差异，并列出会和现有改动撞上的文件；放弃改动后可以马上撤销。
- 切换分支或合并时会停下并列出即将被覆盖的同名忽略文件（如 `.env`）。
- 操作失败时写明是哪个项目的哪个操作。

### 密钥检查

- 提交和推送前在本机检查密钥和密码，写明文件和行号；可选安装 Git 钩子，让终端里的提交也先检查。
- 后台扫描全部历史，已推送的密钥会持续提醒直到标为已更换，并给出更换去向。
- 所有检查都在本机进行，发给 AI 的内容用同一套规则遮盖。

### 预览和对比

- 支持 Markdown、代码、图片、SVG、PDF、声音和影片；图片和 PDF 支持前后对比，点击可放大、缩放和拖动。
- Markdown、GitHub 首页和 Wiki 直接离线显示 Mermaid 图和公式。
- 文档里的网络图片默认不加载，可在设置里打开，只存内存不写硬盘。
- Word、PowerPoint 和 Excel 按内容对比，标出改动的词、页和单元格。
- 压缩包（zip、7z、tar 等）在内存里列出和对比内容，有密码时询问但不保存。
- draw.io 图直接在图上标出新增、删除和修改。
- 太大或不支持的文件说明原因、大小和 MD5。

### GitHub 和 Wiki

- 仓库首页、star 和 fork、CI 和日志、拉取请求、Issue、发布版本和附件；可新建仓库，推送与否由你选择。
- 分支保护：查看分支的要求、来源和适用对象，支持新建、修改和停用规则集。保存前并排显示前后变化，会把自己挡在外面的先提醒，也可恢复历史规则。
- 推送、合并和变基前提示会不会被 GitHub 规则挡住及具体规则；拉取请求被挡住时说明还缺什么。
- 支持把项目里的文件夹或 GitHub wiki 当作 wiki 读写，编辑时边写边看。

### 看板

- 读取本机 Claude Code 和 Codex 的对话，以及项目里的 `TODO.md`、`PLAN.md` 等文件，整理成想法、计划、进行中、待验收和完成五栏，旧卡片可收进归档。首次读取对话前会询问你。
- 拖动整理，勾选可写回文件；标题写 `[状态-类型] 标题` 自动归类，感叹号表示重要程度。新任务可写入待办文件并先预览写入行；待办文件改名后，只要旧文件消失且新文件含相同内容，卡片标签、重要程度、标题、位置和指定对话都会保留。
- 支持标签、搜索、排序和分组，也能让 AI 重新起标题或建议先后顺序，发送前写明对象和估算费用，新旧对照勾选后采用。
- “对话”视图展示每个对话的状态、步骤、改动文件、后台任务和 token，两个对话改同一文件时提醒；支持列表、平铺、时间线和三种关系图，关系图打开时自动聚焦正在工作的或带队的对话。
- 清晰展示每个对话最后一轮的结果（做完了、等你回答、停下还差几步、被停下或失败，看不出的照实写），不依赖标题标记；橙色只标示当前轮到你的，等你处理的排在最前面。
- 同一对话换了文件续写时仍合并为一张卡片，保留旧卡片上的整理信息，打开可连续阅读并跨文件搜索，永久删除时整组一起删。
- 垃圾桶分成“你删掉的”和“程序收走的”，各有全选；只有每条回答都在新对话里读得到的旧对话才自动收走，否则保留并标明“从这里分出去”。你可随时把对话移到垃圾桶再放回，只有“永久删除”并确认清单才会删文件；若会丢掉其他对话的开头会提前列出。
- 有新的作废对话进入垃圾桶时，看板上方出现一次提示（个数和大小），不会自动删除。
- 归档的对话单独收在“对话”最下面（含只读的 Claude 桌面版归档），平时只显示个数，可打开、查找和取消归档，不会进入垃圾桶。

### 工位

- “工位”把带队的对话和它派出的对话、子代理围在一起，显示各自状态、步骤和结果；要你处理的单独列在最上面，包括项目读许可、对话访问申请和等你同意的 Git 操作，并直接写明是哪种 Git 操作。先列等你回答的，包括智能体最后问你的那句话，后台还有东西在跑时也马上列出来；支持回放今天任意时刻。人多时每个只写状态，指上去或点开看其余的。
- 每张桌子上立着一块名牌，例如 Kim、Wang Liang、ゆき，几个同样的智能体坐在一起也叫得出是哪一个。名字随机、来自 20 种语言，同一个对话一直用同一个，同一间办公室里不重名；只在工位里看得到，不改对话的标题。
- 提供可旋转的立体办公室视图：每个带队对话一个办公区，新对话和子代理从门口走入就座，派活、汇报和合并看得见传递过程；窗口太窄、无显卡加速、动效关闭或太慢时自动换用平面版，右上角可随时切换。
- 与“对话”列表使用同一套完成状态判断，带 `[WIP]` 等标记而停下的对话同样显示为“停下了，等你接着说”。
- 子代理（含 Codex 子代理）归在派出它的对话下面，遇到问题交给上级；刚回复的对话显示正在工作，钩子先报收尾但清单未做完时会写明还差几步。
- 读得出新版 Codex 短脚本里实际执行的命令、修改的文件和 MCP 工具（各算一次），并列出 Codex 后台命令的类别、用时和结果；0.176 起运行中可见，0.162 到 0.175 结束后可见，更早版本会提示可能不全。后台命令还在跑时显示“正在工作”。有要你回答的问题时，先显示问题。
- 工位的额度行在“要你处理”下面，显示各家订阅照当前速度撑不撑得到重置。
- 侧边栏项目图标下有两盏小灯提示智能体正在开发，悬停看详情、点击直达工位；等你决定显示橙色问号，额度用完显示灰色时钟，收起或折叠时也有提示，可在“设置 → 通用”关闭“小灯闪动”。
- 同一份动作记录只在内存里留一份，三天未打开的项目会释放占用；很久没打开的大项目再次打开会多花几秒。

### AI 和 MCP

- 可写提交说明、解释冲突和集成方式、改选中的几行、回答项目问题。写提交说明时切到别的页面或项目也不会中断，随时能停；写完之前不能提交，也不能改动已暂存的内容；你改过的说明，重写前能先看原稿再决定。支持 Claude、OpenAI API、DeepSeek 等云端模型，以及 Ollama、LM Studio 等本地模型和可命名的自定义网关；不配置就不会用到 AI。
- “设置 → AI 服务”按付费方式分组（订阅账号、API 密钥、自己的设备），把 OpenAI API 和 ChatGPT 订阅分开标明，并写明当前选中由谁付费。
- “问 AI”会自行查阅文件、历史、占用空间和 CI 并列出查过哪里，但只提议 Git 操作，先预演、经你同意才执行。路径写得不标准也能认出是哪个文件，哪一步没做成，指上去或点开就看到原因。切到别的项目或页面时接着回答，写好或等你同意时会提醒，点一下回到那段对话；没发出去的话按对话保留。
- 独立的“设置 → MCP”页：最上方是“本程序自己的服务”，支持一键接上或断开 Claude Code、Codex 和 Antigravity，可展开查看 15 个工具（13 个只读，另有 `request_git` 和 `ask_talk`）并复制 `owo-git-agent mcp` 命令；接上 Antigravity 时只改它自己那一条且不启动 `agy`，文件读不懂就不写。
- 下方管理外部 MCP 服务器，支持令牌和其他请求头（如 `X-API-Key`），对需要在网页登录的服务器会明确提示原因。
- 内置 MCP 市场：搜索 GitHub 的 MCP 目录，第一次先征得同意，添加前展示完整命令和所需变量；添加后默认关闭，点“运行一次”才启动，下载时可随时停止，版本固定并手动检查更新。支持 npm、PyPI、Docker 和 https 网址。

### 用量和额度

- “设置 → 用量”提供年度日历和费用估算，分“本程序”“派出的任务”“外面的对话”三组并各带说明；本地模型单独成组。套餐内与按量付费分开统计，分不清的标为“未知”，一个提供商可存多个密钥（保存在系统密钥环里），在它的“设置”里点一下就切换。
- 显示 Antigravity 的套餐，例如 Pro。
- 有几个账号时，订阅额度按账号收成文件夹，API 额度按提供商收成文件夹，前面有小标记，收起时就写着还剩多少；只有一个账号时平铺。
- “外面的对话”把终端、Claude 桌面版和编辑器里的 Claude Code、Codex 对话按天、模型、项目和程序统计（须先允许读取对话）；只留数字不留内容，关掉许可即删除，有读不出的记录会写明，走 API 估算仅作比较。
- 看板 → 对话最上方有一张卡片写着整个项目从头到尾用了多少 token（外面的对话、派出的任务和问 AI 去重相加），点开分成新读取、写入缓存、输出和从缓存重读四项，可按月、模型、智能体和前十个对话展开。更早缺失记录按有提交的天数另行估算，数过的数字即使原记录被删也会保留。
- 在终端里接着 Claude Code 任务对话说过话后，任务每一轮只计算自己的用量，终端里的部分归入“外面的对话”。看板上的对话只在明确知道速度档位时估算金额（如 Codex 普通速度），否则标为“未知”。
- 订阅账号支持余额查询和提醒，套餐外有 credits 时也会另起一行显示。
- 只读 `quotas` 工具让外部智能体、派出的任务和“问 AI”查询各已安装智能体（Claude Code、Codex 和 Antigravity，Antigravity 按英文组名分列）的剩余百分比、重置时间（带时区）、当前速度下撑不撑得到以及你留给自己的份额，外部智能体在哪个文件夹里都能查，不含账号、邮箱、金额和读数历史；读不到会写明原因。
- 在“设置 → AI 服务 → 订阅账号”里点开 Claude Code、Codex 或 Antigravity 的设置窗口，可分别设置 5 小时额度（默认 10%）和每周额度（默认 5%）留给自己的百分比（0 到 90，0 为不留）；Claude Code 和 Codex 用到这条线时会停下：不再派活和续做，任务停在完整的一步，接上钩子的终端命令也先停住（保存和提交除外），并通知你。你可以放行到重置，或改成只提醒。Antigravity 没有接钩子的地方，只提醒，不拦。Antigravity 只读额度和套餐名称，不显示 credits、模型和档位，没有 `agy` 时不出现，工位上方额度行按组显示。

### 智能体与技能

- 把任务交给 Claude Code 或 Codex：在一个输入框里写下要做什么，旁边选模型（可先看清单，部分订阅型号需要许可后才会读取）、思考档位、四种权限、做完以后的检查，以及在哪个文件夹里做，按 Enter 就开始；过程实时可见，验收时可采用、退回或整笔撤回。默认禁止推送；因为它们直接读取文件（包括 `.env`），每个项目单独询问许可。外部智能体第一次读一个项目前也会先问你，所有项目的许可都在“设置 → 许可”里管理。
- 任务可以交给订阅、API 或本地模型。新安装时选模型只列 Claude Code 和 Codex。设好的提供商会加入清单，面板底部可添加提供商。即使删除设置，也能看到项目上次用的模型和当前任务的模型。可按来源搜索，看到费用、可用权限和用不了的原因。第一次派发前可测试工具并随时停止。试用前会核对预演时的地址、模型和密钥。任务清单、详情、看板和工位显示模型和提供商。任务清单和详情还显示累计费用。只回话、没动手时可以接着说或换个模型。
- 看板卡片可以直接变成任务的草稿，草稿跟着卡片走，不会混到别的任务里。
- 任务的 Git 命令先预演并备份再等你同意，会丢掉未提交内容、储藏或无分支提交时会停下或列出。
- 任务里的 Git 替身只向验证过的本机服务申请写入。每轮单独发放口令，项目命令不再从环境变量拿到 MCP 口令，任务内的 MCP 连接也不会退回全局身份。
- 从其他工作目录派发“直接在项目里做”的任务时，看差异、采用和撤回都使用主项目。
- 同一项目里有原地任务正在启动、改文件或运行检查时，撤回旧任务会停下，保留正在做的改动。独立工作树撤回中断后可以重试。手动删掉任务文件夹后，撤回前仍会列出子模块里没推送的提交和备份，同意后才清理。子模块里只被本机标签指到的提交也会查。启动失败时，若新的工作树已有改动，会保留目录和失败的任务。
- 外部智能体在自己终端里也能接入本程序查看状态、看板、冲突、CI、历史、占用空间和额度，并申请 Git 操作；界面会列出谁在访问什么，可随时暂停。不在项目列表里的，写出它在哪个文件夹；能加的旁边就有添加按钮，不能加的说明该在哪里打开。
- 同项目的智能体可以互看对话、向 Claude Code 或 Codex 的对话副本问一句。首次弹窗可选“允许这个项目”或“只这一次”，旧的互看许可继续只管阅读。按量计费或计费不明的提问逐次确认。给出去之前遮住密钥。
- 提问前显示重读的对话约有多长，问答记录里也会分别显示对话长度和实际用量。可随时在“设置 → 许可”收回许可、停止提问或清空已结束的记录。
- 可开启“外部的智能体用 Git 之前先问我”（默认关）：在终端里的 Claude Code 或 Codex 执行会改东西的 Git 命令前先停住，经你看过命令和预演并同意后才继续，拒绝可附理由。命令按程序、选项、引号里的文字和连接符号分颜色，一行里有几条命令一眼看得出。看不清在哪里运行、没法预演的也会问，一行改动几个项目时一次看全。最多等 10 分钟，超时算拒绝；退出程序前会说还有几条在等，它们不会运行。本程序未打开时命令照常运行并在下次打开时列出漏看的条目。这是提醒，不是保险。
- 可开启“实时跟随”（默认关），让工位和对话实时显示外部智能体的进度和等待状态，开启前会列出要写入的设置。
- 技能页单独识别 Antigravity 与 Gemini CLI（两者共存时分开列出），开关技能只修改对应设置里的那一处并保留原有排版和换行，按项目关闭 Antigravity 技能会提醒它进入 Git 并影响他人。
- 自带通用技能包，教智能体配合看板、预演、密钥检查、排队、子代理汇报和额度规则（带队派活前和每完成一块先查 `quotas`）。Antigravity 忽略项目里指向外部的软链接，因此装给所有项目时 Antigravity 才看得到。
- 重的活排队做：`owo-git-agent queue -- 命令`。多终端或智能体同时构建、测试时默认一次只跑一个，按重要程度和等待时长排序，磁盘空间不足先等一等。

### 界面和系统

- 提供“玻璃”和“经典”两套功能相同的界面；玻璃界面照 iOS 27 的样子画，菜单从按钮展开，“设置 → 通用”里能调玻璃的透明度；支持中文、英文、德文，浅色、深色、跟随系统，以及手机宽度。
- 平滑过渡：展开收起推开下方内容，暂存、置顶和移动卡片时行会滑到新位置，换页淡入，菜单从按钮弹出；打字、快捷键和拖动保持即时响应。可在“设置 → 通用”关闭动效。
- 键盘操作按钮、开关和勾选框时，在执行和保存期间保持焦点并防止重复触发。
- 独立窗口、托盘和系统通知；右键托盘图标能看到等你回答的问题、正在干活的智能体和剩余额度，点一下直达。也可在浏览器打开，支持开机自启。菜单启动失败提示跟随系统语言（中/英/德，其余英文），命令行保持英文；Windows 上未开过窗口或未选语言时，系统通知也跟随系统语言。
- 首次打开提供一分多钟的自动播放引导（无需先有项目），支持暂停、跳过、逐步观看和按段挑看，之后可在“设置 → 通用”续看或重看；认位置的导览改为可选。引导也讲项目许可、托盘和留给自己的额度。
- 标题栏显示版本和构建号（如 `v1.0.0 (build 202612260030)`），“设置 → 关于”和 `owo-git-agent --version` 还显示代号和提交编号。
- “设置 → 关于”里可给本程序加星（或点“已经加过了”），首次加星有猫头鹰接星惊喜，之后立体办公室墙上挂星、门上坐着戴星星帽的猫头鹰，也可在同一处收起；按 Esc 可跳过，动效关闭时直接显示末帧。
- 每日自动检查更新，打开“自动更新”后在空闲时自动安装；只安装作者签名版本，启动失败会自动回退。
- “设置 → 反馈”：按类型填写（问题、新功能、文档、其他），看过将要公开的全文，再用自己的 GitHub 账号提交成本项目的 Issue；没登录时带你去登录，也可以写邮件。看起来像密钥的内容发不出去。
- 设置没保存成时会直说，不再当作已保存。
- 数据留在本机，无统计和跟踪，只有选用云端模型、或你自己点了发送时才发送所需内容。免费、开源，许可是 AGPL-3.0 加附加条款：改过再分发要公开源代码并保留出处，不想公开的可以取得商业授权。从 GitHub 下载的是社区版（Community），每次打开时提示一次。

### 还没有验证的

- 安装包仅提供 Windows 和 Linux，macOS 需自行从源码构建，尚未有人在 Mac 上实际打开界面。
- 在 Linux 上开发和日常使用。Windows 11 上实际试过安装、打开、签名密钥、命令行登录 GitHub 和任务栏（无黑窗口、覆盖安装后自动启动）；其余功能只有自动测试。Windows 程序未购买系统认可的签名，首次打开会提示来源不明。
- Windows 上尚未实际试过：令牌登录 GitHub 和识别已有公钥、退出再登录、开机自启、系统通知（含跟随系统语言）、两套界面完整交互、排队的命令、换一种终端（cmd、Git Bash、PowerShell 7）、Claude Code 的两种钩子（实时跟随和用 Git 之前先问）。Codex 的钩子曾在 Windows 上接过，要 0.180 或更新的版本。
- Claude、OpenAI API、DeepSeek 等云端模型只用模拟服务器测试过（DeepSeek 余额于 2026-12-24 用真实账号查过）；ChatGPT 于 2026-12-25 用 Pro 账号登录成功，但提问、从同账号 Codex 读额度以及一小时后续期尚未核对。“问 AI”的工具用本机 Qwen3.5-9B 实际试过。
- Codex 只用真实账号试过手动模式；Claude Code 用真程序加本地假模型试过四种模式，真实账号、自动审查、套餐等级和 credits 以及 `quotas` 的真实读数尚未验证。
- 申请 Git 操作只用替身试过。跟随钩子的耗时和 token 变化还没用真程序量过。
- 新建仓库、合并 PR、发布版本、上传 GPG 公钥等修改 GitHub 的操作，以及分支保护和推送前提醒，只用模拟 GitHub 测试过（规则集接口曾在真实 GitHub 上逐条核对）。
- 尚未从真实的 MCP 市场目录添加并运行服务器；GitHub 也未明确说明是否允许桌面程序直接查询其目录。
- 1.0.0 是第一个公开版本，自动更新只在自动测试里走过完整流程。对话记录里的输出 token 是不是最终值、Codex 记录的 `source`/`originator` 分类、手机宽度、读屏软件、Safari 和 Firefox 尚未核对或测试。
- Linux 上已经用真实的 Claude Code 或 Codex 走过互看对话、互相问一句、到线停下、读代码前询问和 Git 的“先问我”。互相问一句用真实订阅试过 Codex 问 Codex，向 Claude Code 提问还没试。Codex 的到线停下和“先问我”还没试，钩子须在 Codex 里手动确认。
- 派任务还没用真的在线 API 试过。用自己网关里的模型，2026-12-28 在 Windows 11 上派过一次小任务：批准、运行命令、停止和接着说都走得通，但那个模型没把事情做对。互看对话、互相问一句、到线停下和 Git 的“先问我”还没在 Windows 真机上试过。托盘菜单在 Windows 11 上点过。
- 完整限制见[设计文档](https://github.com/OwOTeam/OwO-Git-Agent/blob/main/docs/DESIGN.md)第 9 节。

### English summary

“Big Bang”, the first public release. OwO! Git Agent is a Git client that runs on your own computer, in English, Chinese and German.

- **Projects and files**: All projects in one sidebar with groups, quick switch, take-over (`git init`), file tree with editing, `Ctrl+F` / `⌘F` find across files, previews, diffs, Wiki, README and CI logs, terminal, disk usage and offline package lists (npm, pnpm, Yarn, Cargo, Go, Dart/Flutter).
- **Everyday Git**: Stage (by hunk or folder), commit, history graph, blame, contributors, branches, tags with server sync, remotes, work trees, submodules, GPG signing, ignore rules, and transfer progress cards (including initial repo pushes, tags, wikis and submodules).
- **See it before it happens**: Operations run on a copy first with before/after graphs and conflict explanations without “ours” and “theirs”. Merge and rebase are both rehearsed with a recommendation; risky actions are backed up, and ignored files that would be overwritten stop the action.
- **Secret checks**: Local secret scanning before commit and push (with an optional Git hook) and across full history in the background, plus redaction for AI requests.
- **Previews and comparisons**: Markdown, code, images, SVG, PDF, audio, video, Office files, archives (in memory), draw.io diagrams, and offline Mermaid and math. Online images stay off until enabled.
- **GitHub and Wiki**: Home, CI logs, PRs, issues, releases, branch protection rulesets with before/after diffs and pre-push rule warnings, plus project-folder or GitHub wikis.
- **Board**: Reads plan files and, with your consent, Claude Code and Codex conversations into five columns plus archive. Keeps card metadata when task files are renamed; merges multi-file conversations into one card; shows each conversation's outcome without relying on title marks; separates your trash from program-sorted entries and keeps archived conversations (including Claude desktop's) apart.
- **Desks**: Shows lead conversations, delegated talks and subagents (including Codex) with live status, steps, replay, a rotatable 3D office (with automatic flat fallback), a name plate for every desk in one of 20 languages, only the state of each desk when there are many, sidebar activity lamps, Codex script/background commands, quota pace, and lower memory use with three-day eviction of idle projects.
- **AI and MCP**: Optional AI help across providers grouped by how you pay (`OpenAI API` separated from `ChatGPT`), read-only Ask AI tools and proposed Git actions, a dedicated MCP page with this program's own 15-tool server (one-click connect for Claude Code, Codex and Antigravity, plus `owo-git-agent mcp`), external MCP servers with custom headers, and an MCP market (npm, PyPI, Docker, https) that pins versions and waits for “Run once”.
- **Usage and quotas**: One folder for each account; Annual calendar and cost estimates grouped into this program, dispatched tasks and outside conversations; a lifetime project token total split into four kinds (with kept counts and commit-day estimates); per-round Claude Code counting and speed-aware Codex cost rules; balance alerts and credits; and the read-only `quotas` tool with per-agent 5-hour (default 10%) and weekly (default 5%) reserve lines, including Antigravity via `agy usage --json` (shown per verbatim group name in Settings, the desks pace bar and `quotas`, hidden when `agy` is missing, with the reported plan name and no credits, model or effort controls).
- **Agents and skills**: Dispatch tasks in one box using Claude Code or Codex subscriptions, configured APIs, or local models. Check tool use before dispatch, review the result and retry an interrupted discard. Let external agents inspect projects with consent, request Git actions, read conversations in the same project and ask a question on a copy. Optionally hold terminal Git changes for up to 10 minutes before they run (reminder, not a lock) and follow agents live. The Skills page recognizes Antigravity separately and edits only the chosen setting. The built-in skill pack includes quota rules and needs a global install for Antigravity. Use `owo-git-agent queue -- command` for heavy work.
- **Interface and system**: Feedback from the settings becomes an issue of this project, after you have seen it in full; Glass and classic interfaces, smooth transitions with a motion toggle, focus-preserving keyboard controls, own window/tray/system notifications (following system language on launch errors and on Windows), a 75-second auto-playing guide with an optional tour, version and build number, a star surprise and 3D office keepsake, signed daily auto-updates, local-only data with no tracking, and the non-commercial Community license.

Not yet verified in real environments: macOS packages (source build only); Windows beyond install, launch, signing keys, CLI GitHub sign-in, taskbar and connecting Codex 0.180 or later (unsigned binary; the hooks of Claude Code not tried there); real-account tests for cloud AI models (except DeepSeek balance), ChatGPT prompts/quotas/renewal, Claude Code tasks and `quotas` readings, GitHub write actions and branch protection UI, Git hold and reserve enforcement in Codex (its hooks require confirmation), live-follow timing and token impact, dispatch to real APIs or local models, these new agent flows on a physical Windows machine, real MCP market runs, updates from an earlier public release, transcript output-token accuracy, Codex origin labels, phone widths, screen readers, Safari and Firefox. The conversation, read-consent, reserve and Git-hold flows were exercised on Linux with Claude Code or Codex. Codex has asked another conversation of Codex with a real subscription; asking Claude Code has only been tried with a local stand-in for the model.
