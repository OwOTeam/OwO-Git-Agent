# 变更记录

## [Unreleased]

### 重的活排队做

- 新命令 `owo-git-agent queue -- 命令`：几个终端或智能体同时构建、测试时，一次只跑一个。命令仍在原来的终端里运行，输出和退出码不变，不用打开窗口。
- 重要的先跑；同样重要时短的先跑，等得越久越靠前。会显示前面还有几个、大约等多久。
- `owo-git-agent queue` 看队伍，`queue cancel` 取消自己的。中途被杀掉的会自动让出位置。
- 跑满两小时的命令接着跑，但让出位置，后面的不再等它。只有写了 `--limit` 才到点结束。
- 同一条检查在同一个提交上已经通过就不再跑，并写明；`--again` 一定重跑。
- 同一个项目的两个工作树共用一个编译目录时会提醒：Cargo 可能跑了另一个的代码，这样的“通过”不算数。
- 空间不够时先清掉这个工作树自己的旧缓存，还不够就等，让别的先跑。会算上 `/tmp` 对每个用户的限额。
- 空间满了、超时和被中断会写明不是代码的问题，并自动再排一次。
- 从本程序开的任务，做完后的检查自动排队。
- 两套界面的项目列表下面显示几个在跑、几个在等；点开能插队、暂停和取消。

### 看板

- 新增“待验收”一栏，放 AI 已经做完、还等你检查的事。标题写 `[review]` 就会进去；以前这样的卡片在“进行中”。
- 新增“归档”，收起不用再看的卡片。标题写 `[archived]`，或者拖进去。里面的事又有动静时会标出来。
- 待办文件里早就勾掉的事合成一张卡片，“完成”那一栏不再被旧事占满。
- 把卡片拖到不能放的地方时，会说明为什么。
- 退回 0.1.0 时看板照样能打开：待验收的显示在“进行中”，归档的显示在“完成”。

### 预演和文字

- 预演的动画里，飞走的文件不再多出圆点，字也不再挤在一起。
- 德文界面里，“暂存”到处都用同一个词（vormerken）。

### 看得更清楚

- 选模型时，“云端”“局域网”“本地”写在服务商名称的右边，不再单独占一行；“设置 → AI 服务”里也一样。
- 标签列表直接写明每个标签是不是和服务器一致，也列出只在服务器上的标签。“同步标签”让你勾选要推送和要取回的；两边不一样的只说明差别，不移动。查不到服务器时写明原因和上次查到的时间。有几个远程时可以选和哪个比较。
- 修复：比较两个提交或分支时，如果只有另一边有新内容，以前只有两个数字；现在也列出这些提交和文件。
- “这个提交包含的文件”可以按文件夹查看：每个文件夹写明里面改了几个文件，能逐个或一次全部收起。默认仍是列表，选过的视图对所有项目生效。比较两个提交时也一样。

### GitHub

- 新增“分支保护”：选一个分支，看 GitHub 对它有哪些要求、来自哪里、管不管你。新的规则集和旧的分支保护一起显示，不认识的规则也会列出来。只能看，修改有链接直接到 GitHub 上对应的那一页。
- 推送前先说会不会被 GitHub 的分支规则挡住，并写出是哪一条、来自哪个规则集。要通过 PR 才能改的分支，旁边就能新建分支。只提醒，照样可以推送。一次推几个分支或推到几个地址时，每个都会写出来；推标签时，写明 GitHub 上有没有针对标签的规则。
- 合并和变基的预演里，写明之后推送时会不会被挡；两种做法不一样时分别写。
- PR 被规则挡住时，写出还缺什么，例如还差几个人批准、哪项检查没通过。
- 推送被 GitHub 拒绝后，直接显示 GitHub 写的原因。因为推送里有密钥而被拒绝的，不再说成分支受保护。
- 分支列表里，受保护的分支带盾牌标记。

### 新增

- 接管还没有 Git 的文件夹：拖进窗口、扫描时选到，或者从设置里选。先说明会发生什么，同意后才执行 `git init`，原有文件不动，也不自动提交。接着建议忽略哪些内容，列出第一次提交的文件，检查密钥后由你提交。
- 管理工作目录（worktree）：同一个仓库可以同时打开几个分支，各在一个文件夹。可以从分支或提交新建，在侧边栏里切换过去，锁定、删除，以及清理文件夹已经不在的记录。删除之前列出会丢掉什么，没提交的改动先存进备份。
- 子模块：列出每个子模块从哪来、该停在哪个提交、现在停在哪，下载和更新到记录的提交。先写明会联系哪些服务器，同意后才联网；里面有没提交的改动就不动。拉取或切换分支以后对不上会提醒，提交时要是会把子模块退回去，也先问一次。
- 子模块变了什么写得清楚了：历史、改动和对比里列出多了哪些提交，少了哪些；切换分支、拉取和合并之前，写明哪个子模块会从哪个提交到哪个提交。推送前，如果用到的子模块提交还没推送，会提醒你别人下载不了。
- 可以添加和移除子模块，改它的地址，换到服务器上最新的提交。联网之前写明会联系哪里；移除之前列出会失去什么，历史留在电脑上。做完都停在“已暂存”，由你提交。
- 子模块可以像普通项目一样打开，在里面看历史、提交和推送；它在列表里排在主项目下面。AI 能不能读它的代码单独问。两边把子模块换到不同的提交时，会写出各是哪个、各多了什么，选一个或者去里面合并。

### 修正

- 扫描文件夹时可以用 `~` 代表个人文件夹。以前引导里的例子就是这样写的，但填了会提示找不到。
- 同一个仓库的几个文件夹不再同时执行会改动仓库的操作。以前两边同时提交，其中一边可能会失败。
- Git 设置里开着 `submodule.recurse` 时，在程序里放弃改动、切换分支或移回提交，不再丢掉子模块里没提交的改动。
- Git 设置里改过 `diff.submodule` 时，子模块的差异也能正常显示。
- 任务的文件夹里，子模块有没推送的提交或没提交的文件时，采用前会停下，撤回前会列出来。以前会不声不响地一起删掉。
- 远程地址的检查更严格。

## [0.1.0] - 2026-12-25

第一个公开版本。OwO! Git Agent 是在自己电脑上运行的 Git 客户端：一处管理所有项目，动手之前先看结果，也可以让 AI、Claude Code 和 Codex 帮忙。[安装方法](https://github.com/OwOTeam/OwO-Git-Agent#下载安装)。

*An English summary is at the end.*

### 项目和文件

- 侧边栏管理所有项目：分组、置顶、筛选，`Ctrl+K` 快速切换。可以扫描文件夹、拖进窗口，或导入 Sublime Merge 的列表。移除前先确认，还能撤销，不会删硬盘上的文件。
- 每个项目都写明有什么等着处理，以及仓库是公开还是私有、是不是自己的。
- 文件树标出改动，点开就能看，也能带语法高亮地修改；可以显示被忽略的文件。
- 在项目文件夹里打开终端。
- 占用空间：看一个项目占多少磁盘、是什么占的、哪些能重新生成。

### 日常的 Git

- 查看、暂存（可按段）、提交、修改上一次提交、放弃改动；双击差异里的一行就能直接改。
- 历史图、搜索、文件历史、逐行作者、贡献者统计，并写明一共有多少个提交和多少人；当前分支始终标在最前面。
- 分支、标签、收起改动、获取、拉取、推送，以及摘取、撤销、移回、整理未推送的提交、比较和操作记录。
- 管理远程仓库和远程分支。
- 签名：选择或创建 GPG 密钥，提交和标签显示是否有效，标签没有签名时先提醒。
- 忽略规则：一处查看和修改所有规则，保存前说明会影响哪些文件，能看出一个文件为什么被忽略。

### 动手之前先看结果

- 会改动仓库的操作先在副本里试一遍，画出前后的样子，写明会变的文件、冲突和会丢的提交，你同意才执行。你决定时项目变了，就重新试一遍再问。命令里的路径也会严格检查。
- 合并前同时预演 merge 和 rebase，给出推荐和理由。
- 冲突界面说明两边各是什么，不用 ours / theirs，可以逐处选择或编辑，随时中止。
- 有风险的操作之前自动备份，可以恢复；强制推送和清理远程分支之前也会。

### 密钥检查

- 提交和推送之前，在本机查一遍密钥和密码，写明在哪个文件的第几行。可选的 Git 钩子让终端里的提交也先检查。
- 在后台查全部历史。已经推送出去的会提醒，直到标为已更换，并说明去哪里换。
- 只在这台电脑上查。发给 AI 的内容用同一套规则遮盖。

### 预览和对比

- Markdown、代码、图片、SVG、PDF、声音和影片；图片和 PDF 可以前后对比，点开能占满窗口、缩放和拖动。
- 文档里的网络图片默认不加载，可以在设置里打开；只放在内存里，不写硬盘。
- Word、PowerPoint 和 Excel：改了哪个词、哪一页、哪个单元格。
- 压缩包（zip、7z、tar 等）：列出并对比里面的文件，有密码时询问，不保存。
- draw.io 图：在图上标出新增、删除和修改。
- 太大或不支持的文件写明原因、大小和 MD5。

### GitHub 和 Wiki

- 仓库首页、star 和 fork、CI 和日志、拉取请求、Issue、发布版本和附件；可以新建仓库，推送与否由你选。
- 把项目里的文件夹或 GitHub 的 wiki 当作 wiki 来读和写，边写边看。

### 看板

- 读取本机 Claude Code 和 Codex 的对话，以及项目里的 `TODO.md`、`PLAN.md` 等文件，列出想法、计划、进行中和完成的事。第一次读取对话前会问你。
- 拖动整理，勾选能写回文件；标题写成 `[状态-类型] 标题` 就能自动归类。
- 从卡片里阅读对话，或回到 Claude 桌面应用里继续。

### AI

- 写提交说明、解释冲突和集成方式、改选中的几行、回答项目里的问题。支持 Claude、OpenAI、DeepSeek 等云端模型，以及 Ollama 等本地模型。不设置就不会用到 AI。
- “问 AI”会自己查文件、历史和 CI，并写明查过哪里。它只能提议 Git 操作，先预演，你同意才执行。可以接上你自己的 MCP 服务器。
- 把任务交给电脑上的 Claude Code 或 Codex：四种权限，看得到过程，验收时采用、退回或整个撤回。默认不允许推送。它们自己打开文件，`.env` 也读得到，所以每个项目单独询问一次，和“问 AI”的许可分开。
- 终端里的 Claude Code 和 Codex 也能读取项目状态、看板、冲突和 CI。自带一个通用技能包，教它们怎么配合。
- 用量日历和费用估算、余额查询和提醒。用 ChatGPT 账号时，如果 Codex 登录了同一个账号，也能看到订阅还剩多少。一个提供商可以存多个密钥，密钥放在系统的密钥环里。

### 界面和系统

- 两套界面，功能相同：“玻璃”和“经典”。中文、英文、德文；浅色、深色、跟随系统；动效可以关闭；手机宽度也能用。
- 自己的窗口、托盘和系统通知，也可以用浏览器打开。可选开机自启。
- 每天检查一次新版本，可以选“告诉我”“自动更新”或“不检查”。只安装有作者签名的版本，启动不了就换回原来的。macOS 上只提醒。
- 数据留在这台电脑上；你选用云端模型时，才会把相关内容发给它。没有统计和跟踪。源代码公开；社区版只能用于个人学习和研究，不可商用。

### 还没有验证的

- 在 Linux 上开发和日常使用。Windows 和 macOS 由自动测试检查过安装、启动和卸载，界面还没有人实际用过，程序也没有系统认可的签名。
- Claude、OpenAI、DeepSeek 等云端模型只用模拟的服务器测试过，ChatGPT 用真实账号登录成功过，还没有核对过提问和额度；“问 AI”用本地模型实际试过。Claude Code 还没有用真实账号跑过完整的任务。
- 新建、合并和发布等会改动 GitHub 的操作，只用模拟的 GitHub 测试过。
- 完整的限制见[设计文档](https://github.com/OwOTeam/OwO-Git-Agent/blob/main/docs/DESIGN.md)第 9 节。

### English summary

First public release. OwO! Git Agent is a Git client that runs on your own computer, in English, Chinese and German.

- **All projects in one sidebar**, with groups, search, a file tree, a terminal and a view of the disk space they take.
- **See it before it happens.** Git operations run on a copy first. You see the graph before and after, conflicts and commits that would be lost, and then decide. Risky operations are backed up.
- **Merge or rebase?** Both are rehearsed, with a recommendation and the reason. Conflicts are explained without “ours” and “theirs”.
- **Secrets are found on your computer** before you commit or push, and in the whole history.
- **Previews and comparisons** for Markdown, images, PDF, Office files, archives and draw.io.
- **GitHub, wikis and a board** that reads your plan files and, if you allow it, your conversations with Claude Code and Codex.
- **AI is optional**: Claude, OpenAI, DeepSeek or local models. Claude Code and Codex can work on tasks, and nothing is pushed without you.
- Your data stays on your computer. Only if you choose a cloud model does it get what the question needs. No tracking. The source code is public; the Community edition is for personal study and research, not for commercial use.

Used every day on Linux. On Windows and macOS only automatic tests have installed and started it so far, and the program is not signed for these systems, so they warn you at the first start.
