# OwO Git Agent

本机运行的 Git 客户端：侧边栏管理所有项目和文件，合并前先预演，冲突时用大白话解释，可以写 wiki、管理 GitHub 仓库，并可接入本地或云端大模型。界面支持中文、英文和德文，深浅主题跟随系统。

当前版本 0.1.0，在 Linux 上开发和测试。代码按 Linux、Windows、macOS 三个系统编写，也为后两者做了编译检查，但**还没有在 Windows 和 macOS 上实际运行过**。

![新界面，深色：解决冲突，AI 的建议单独标出](docs/images/glass-conflict-dark.png)

## 它解决什么问题

| 用 Sublime Merge 免费版时的问题 | 这里怎么做 |
| --- | --- |
| 晚上太亮，不能换主题 | 浅色、深色、跟随系统；系统切换时界面立即跟着变 |
| 项目横排在顶部，难找 | 侧边栏分组、置顶、筛选；任何时候按 `Ctrl+K` 输入几个字母就能切换 |
| 误点叉号就关掉项目，没有确认 | 移除前必须确认，焦点默认在“取消”，移除后还能撤销；磁盘上的文件从不删除 |
| 冲突提示不友好，不知道该 merge 还是 rebase | 先预演两种方式并给出推荐和理由；冲突按“你的提交 / 目标分支”标明，不用 ours / theirs；可让 AI 逐处给建议 |

## 两套界面

在“设置 → 通用 → 界面”里切换，功能完全相同。

| 界面 | 样子 | 遵循的设计规范 |
| --- | --- | --- |
| 玻璃（默认） | 左边列表，右边内容；控件浮在内容上；平时几乎没有颜色 | 参照苹果《人机界面指南》。按指南设计，不代表苹果的认证 |
| 经典 | 蓝白配色，标签页加卡片 | OwO 设计规范 |

![新界面，浅色：合并前预演两种方式](docs/images/glass-plan-light.png)

![经典界面，深色](docs/images/classic-changes-dark.png)

## 安装

先装好 Git 2.45 或更新（在 2.56.1 上测试）、[Node.js](https://nodejs.org) 22 或更新、[Rust](https://rustup.rs)。Rust 的版本写在 `rust-toolchain.toml`，由 rustup 自动选用；Windows 还需要 Visual Studio C++ 生成工具。然后在本文件夹运行一条命令，缺什么它会告诉你。

Linux 和 macOS：

```bash
scripts/setup.sh
```

Windows（PowerShell）：

```powershell
powershell -ExecutionPolicy Bypass -File scripts\setup.ps1
```

之后可以从系统菜单打开“OwO Git Agent”。更新时再运行一次同样的命令，然后在“设置 → 通用”里退出旧服务。安装只影响当前用户，不需要管理员权限。

| 系统 | 程序位置 | 菜单 |
| --- | --- | --- |
| Linux | `~/.local/bin/owo-git-agent` | 应用菜单 |
| macOS | `~/Applications/OwO Git Agent.app` | 启动台、聚焦搜索 |
| Windows | `%LOCALAPPDATA%\Programs\OwO Git Agent\` | 开始菜单 |

卸载用 `scripts/setup.sh --remove` 或 `scripts\setup.ps1 -Remove`，设置和项目列表会保留。

首次打开时点“添加项目”，可以直接导入 Sublime Merge 的项目列表（只读取，不改动那边），也可以扫描一个文件夹。

## 使用

| 命令 | 作用 |
| --- | --- |
| `owo-git-agent` | 打开独立窗口；服务没运行就在后台启动，终端可以关掉 |
| `owo-git-agent .` | 打开并显示当前目录的仓库，不在列表里会自动加入 |
| `owo-git-agent open --browser` | 用默认浏览器的标签页打开 |
| `owo-git-agent serve` | 只运行服务，不打开窗口，适合没有桌面的机器 |
| `owo-git-agent link` | 给正在运行的服务生成新的登录链接（10 分钟内有效，只能用一次） |
| `owo-git-agent install`、`uninstall` | 加入或移出系统菜单，安装脚本会调用它 |

端口默认 7421，用 `--port` 或环境变量 `OWO_GIT_AGENT_PORT` 修改。独立窗口借用已安装的 Chrome、Chromium、Edge 或 Brave；都没有时改用默认浏览器。

服务只监听 127.0.0.1。要从别的电脑访问，请用 SSH 转发：`ssh -L 7421:127.0.0.1:7421 主机名`。

### 直接修改

在“改动”里双击一行，或点“编辑”，就能改这一段，不用打开编辑器。`Ctrl+Enter` 保存，保存后可以撤销。保存只写文件，不会暂存。文件在此期间被别的程序改过时不会覆盖，输入的内容会保留。

### 文件

侧边栏上半是项目，下半是当前项目的文件树：文件夹可以展开，文件按类型显示图标，有改动的文件标出 A、M、U 等字母。`.gitignore` 忽略的文件不显示。

点文件就打开它。代码带行号和语法高亮，默认只读；点“编辑”后可以修改，`Ctrl+S` 保存，`Ctrl+F` 查找和替换。文件在此期间被别的程序改过时不会覆盖，由你选择保留哪一份。没保存的内容在切换文件和视图时保留，关闭窗口后丢失。

适合改几行：没有补全和错误检查，不代替编辑器。

![新界面，深色：文件树和代码编辑器](docs/images/glass-files-dark.png)

### Wiki

每个项目的“Wiki”有两种来源：

| 来源 | 内容 | 提交到哪里 |
| --- | --- | --- |
| 项目里的 | 一个文件夹里的 Markdown 文件。自动找 `wiki/`、带 `Home.md` 的文件夹或 `docs/`，也可以自己选 | 项目自己的仓库，只提交这个文件夹 |
| GitHub | GitHub 的 wiki 仓库，第一次点“获取 wiki”取到本机 | wiki 仓库，提交后立即推送 |

规则和 GitHub 一样：`Home` 是首页，`_Sidebar` 是目录，`_Footer` 是页脚，链接写页面名即可，也支持 `[[页面名]]`。点指向不存在页面的链接，可以直接新建它。编辑时左边写、右边看；窗口较窄时在两者之间切换。

- GitHub 上的第一页要先在网页上建。**私有仓库要付费版 GitHub 才有 wiki**，用“项目里的”就没有这个限制。
- 单独的 `.html` 文件也能看和改，但会去掉脚本和样式；GitHub 不把它们显示为 wiki 页面。
- Mermaid 图和公式只显示源码。

### GitHub

“GitHub”视图需要登录，登录方法见[签名和标签](#签名和标签)。只支持 github.com。

| 部分 | 能做什么 |
| --- | --- |
| 新建仓库 | 还没有远程仓库的项目：选择归属（自己或组织）、公开或私有，新建后关联并推送当前分支 |
| CI | 查看 GitHub Actions 的运行、任务、步骤和日志，直接跳到第一处错误；重跑、停止；手动启动带 `workflow_dispatch` 的工作流 |
| PR | 新建（没推送的分支会先问是否推送）、查看检查和评审、评论、合并、关闭 |
| Issue | 新建、评论、关闭、重新打开 |
| 发布 | 为已有的标签写说明，可让 GitHub 列出改动；存草稿、加附件、发布 |

公开仓库、发布、合并之前都会再确认一次。删除仓库、逐行评审、需要填写输入项的工作流，请到 GitHub 网页上做。私有仓库的 CI 会消耗每月额度。

读取（CI、日志、Issue、PR、发布、获取 wiki）用真实的 GitHub 核对过；会改动 GitHub 的操作只用模拟的 GitHub 测试过，**还没有用真实账号做过新建、合并和发布**。

### 预览和对比

选中下列文件时直接显示内容，“改动”“历史”和文件树里都可以用。Markdown、SVG 和 draw.io 可以切换到“原始代码”。

| 文件 | 能看到什么 |
| --- | --- |
| Markdown | 排版后的样子，改过的段落和词会标出来 |
| draw.io（`.drawio`、`.dio`、`.drawio.svg`、`.drawio.png`） | 前后两张图，标出新增、删除和修改的图形，并用文字列出每处改动 |
| PNG、JPEG、GIF、WebP、AVIF、BMP、ICO、SVG | 并排、滑动或只看差异 |
| PDF | 找出有变化的页，逐页对比 |
| Word（`.docx`、`.docm`、`.dotx`） | 标题、段落、列表、表格、图片、脚注和批注，改过的词会标出来 |
| PowerPoint（`.pptx`、`.pptm`、`.potx`、`.ppsx`） | 哪些页是新增、删除、修改或移动的，以及每页改了哪些文字、数值和备注 |
| Excel（`.xlsx`、`.xlsm`、`.xltx`） | 哪些单元格、行、列和公式变了；插入行列不会让后面的单元格都算改动 |
| MP3、WAV、OGG、FLAC、M4A、MP4、WebM、MOV 等 | 前后两个版本分别播放，不做对比；能否播放取决于浏览器 |

Office 文件只对比内容，不还原版面：字体、分页和图表的样子请用 Office 查看。只有格式变化时会明确说明。旧格式（`.doc`、`.ppt`、`.xls`）和有密码的文件不能显示。

文件里的脚本和宏不会运行，也不会从网络加载图片。单个文件上限 100 MB。

## 接入 AI

在“设置 → AI 模型”里选择提供商，填写密钥，点“保存并测试”。

| 提供商 | 状态 |
| --- | --- |
| Claude、OpenAI、DeepSeek | 协议已用模拟服务器测试，**还没有用真实账号验证** |
| Ollama、LM Studio、任意 OpenAI 兼容地址 | 同上；本机和内网地址不需要密钥 |
| Gemini、OpenRouter、Mistral、通义千问、Kimi、GLM、xAI | 按公开的兼容接口预置，未测试；Gemini 的地址也未能核实 |

AI 能做四件事：写提交说明、解释 merge 与 rebase 的取舍、为冲突给出建议、回答关于项目的提问。**AI 只给建议，不会自己修改文件、提交或推送。**

隐私：

- 每个项目第一次使用云端模型前都会询问，也可以设为“只允许本地模型”。
- `.env`、私钥等文件不发送；常见格式的令牌会先遮盖。这只是一层保险，不能保证识别所有机密。
- 密钥存进系统密钥环；没有密钥环时存进只有你能读的文件。界面和日志都不会显示密钥。
- 没有保存密钥时，会读取 `ANTHROPIC_API_KEY`、`OPENAI_API_KEY`、`DEEPSEEK_API_KEY` 等环境变量。
- Claude Opus 5.6 要求账号允许 30 天数据保留；不接受的话请换用 `claude-opus-5-5`。

## 签名和标签

打开“设置 → 签名”：选择已有的 GPG 密钥或新建一个，决定提交和标签是否默认签名，再登录 GitHub 把公钥加进账号。登录需要 [GitHub 命令行工具](https://cli.github.com)；没有时可以改用令牌，或复制公钥手动添加。

- 历史、提交详情和标签列表用绿色 **Verified** 标出有效的签名。登录 GitHub 后，以 GitHub 的结论为准。
- 创建或推送没有签名的标签前会先提醒。还没推送的旧标签可以补签；已经推送的不能，因为别人可能已经取走。
- 签名设置写入 Git 的全局配置，在其他程序里同样生效。

需要 GnuPG（在 2.4.8 上测试）。登录和上传用模拟的 GitHub 测试过，**还没有用真实账号走完整个流程**。

## Skills

“设置 → Skills”列出本机 Claude Code、Codex、GitHub Copilot CLI、Gemini CLI、Grok、Cursor、OpenCode 的 skills，说明开发者、用途、用法和触发方式。可以对所有项目或单个项目开关；agent 没有提供对应开关时会写明原因。

“搜索市场”使用公开目录 [skills.sh](https://skills.sh)，搜索词会发送给它。skill 会指挥 agent 做事，安装前请先看内容和扫描结论。

## 看板

每个项目的“看板”把你和 Claude Code、Codex 的对话整理成四栏：想法、计划、进行中、完成。程序只读取这台电脑上的对话记录，从不改动它们。

- **不漏掉**：AI 说过“还没做”的、提议了没开始的、你说“以后再做”的，都会列在“想法”里。之后做了就自动去掉。
- **不重复**：记下新想法时，会提示以前在哪个对话里提过、看板上有没有类似的。
- **查得到**：点开卡片能看到原话和对话名称，还可以复制命令，在终端里继续那个对话。
- **标题标记有效**：对话标题开头写 `[done]`、`[WIP]`、`[paused]`、`[等待…]`、`[deprecated]`，卡片就放进对应的栏。没有标记时由程序推断，并写明理由。
- **可以改**：拖动卡片，或点开修改标题、备注和状态。你改过的卡片，程序不会改回去。

对话常开在上级文件夹时（例如 `shop/` 下面有 `backend` 和 `frontend` 两个仓库），勾选“包括上级文件夹里的对话”。

“用 AI 归纳”是可选的，本地和云端模型都行：它把同一件事的卡片合并，写一段现状说明，并且可以撤销。只有点这个按钮时，提问和回答的摘录才会发给模型。

## 安全网

合并、变基、拉取、修改上一次提交、放弃改动、删除分支之前，都会自动备份当时的状态，在“分支与备份”里可以恢复。备份是仓库里的 `refs/owo-backup/…` 引用，普通的 `git push` 不会推送它们。放弃的新文件会移到 `.git/owo-trash/`，需要时手动取回或清理。

后台只做 fetch，从不自动 pull，不会自己改动你的文件和分支。

## 数据和日志

| 系统 | 设置、提供商 | 项目列表、看板、GitHub 的 wiki、登录令牌、日志、窗口配置 |
| --- | --- | --- |
| Linux | `~/.config/owo-git-agent/` | `~/.local/share/owo-git-agent/` |
| macOS | `~/Library/Application Support/owo-git-agent/` | 同左 |
| Windows | `%APPDATA%\owo-git-agent\config\` | `%APPDATA%\owo-git-agent\data\` |

设置环境变量 `OWO_GIT_AGENT_HOME` 可以把全部数据放进另一个文件夹。

日志在数据文件夹的 `logs/` 里，每天一个文件，保留 7 个，每行一个 JSON。出错时用接口返回的编号查找对应的行：

```bash
grep 编号 ~/.local/share/owo-git-agent/logs/*.jsonl
```

日志不含密钥、提交说明和代码。级别用 `OWO_GIT_AGENT_LOG` 调整，例如 `debug`。

## 文档

- [设计](docs/DESIGN.md)、[接口](docs/API.md)、[决策记录](docs/adr/)、[变更记录](docs/CHANGELOG.md)
- [给 Go 开发者的 Rust 导读](docs/guides/rust-for-go-developers.md)：用这个项目的代码学 Rust
- [开发约定](CLAUDE.md)
- [第三方内容和许可](docs/THIRD_PARTY.md)

许可证尚未决定。
