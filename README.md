# <img src="web/public/icon.svg" alt="" width="40" align="center"> OwO! Git Agent (Community)

**简体中文** · [English](README.en.md)

**智能体在干什么，一眼看见；Git 要改什么，先演练再动手。**

OwO! Git Agent 是在你自己电脑上运行的 Git 客户端。Claude Code、Codex 在哪个项目里、做到哪一步、是不是在等你，都摆在“工位”上。它们和你自己要做的提交、合并、变基、推送，会先在副本里走一遍，你看过结果，点了同意才执行。

![工位：带队的对话和它派出的对话各占一张桌子，要你处理的列在最上面](docs/images/glass-desks-dark.png)

**社区版**免费、开源，许可是 AGPL-3.0，见[作者和许可](#作者和许可)。当前版本 1.0.0（Big Bang），安装包面向 64 位 Windows 和 Linux，macOS 可从源码构建。

[安装](#安装) · [五分钟上手](#五分钟上手) · [使用指南](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Home.zh) · [User guide in English](https://github.com/OwOTeam/OwO-Git-Agent/wiki) · [技术参考](#更多说明)

## 独家功能

### 工位：智能体在干什么，一眼看见

- **谁在做什么**：带队的对话坐中间，它派出的对话和子代理围着它，各写着在做、做完了、失败了，还是在等你回答。
- **要你处理**：等你回答的问题、等你同意的 Git 操作，排在最上面，点一下就到。
- **往回看**：拖动时间，或者回放今天的任意一段，看它们怎么分工、什么时候合并。
- **额度够不够**：各家订阅还剩多少，照现在的速度撑不撑得到重置。到了你留给自己的线，新任务不再开始。

### 先演练，再动手

1. **在副本里走一遍**，你的文件和分支都没动。
2. **给你看前后**：分支会变成什么样，会不会冲突，会丢掉什么，推送以后谁能看到。
3. **你同意才执行**。中间项目变了，就重新演练再问你。
4. **先留备份**，在“分支与备份”里能退回去。

智能体也要过这一关：本程序派出的任务要提交、合并、推送时会停下来问你。你在终端里自己开的 Claude Code 和 Codex，打开“用 Git 之前先问我”以后，改动 Git 之前也先等你。这是提醒，不是保险：脚本里夹带的 Git 命令拦不住，本程序没开着时命令会直接运行。

![Claude Code 想要推送：先看完整的命令、执行之后的样子和后面还会运行什么，再决定同不同意](docs/images/glass-ask-before-git-light.png)

### 还有这些

| 功能 | 说明 |
| --- | --- |
| [派任务](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Agent-Tasks.zh) | 写一句要求，选模型和权限。可以用 Claude Code、Codex 的订阅，也可以用自己的 API 或本地模型。做完先看改了什么，再采用或撤回 |
| [自动的看板](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Board-and-Labels.zh) | 对话、`TODO.md`、计划文件自动变成卡片，说过“以后再做”的也不漏 |
| [智能体互相问](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Conversations-and-Desks.zh) | 同一个项目里，Codex 可以看 Claude Code 的对话，也可以问一句。第一次先问你，随时能收回 |
| [看得懂的冲突](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Pull-Push-and-Conflicts.zh) | 合并和变基并排比较，写明各要解决几次冲突。两边按实际来源标明，不用猜哪边是“ours” |
| [拦下密钥](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Git.zh#密钥检查) | 提交和推送之前，看起来像密钥的内容会拦下来 |

![解决冲突：两边写明来自哪个分支，AI 的建议单独标出](docs/images/glass-conflict-dark.png)

## 基础功能

- **日常的 Git**：按文件或按段暂存，查看历史和逐行作者，管理分支、标签、子模块和工作目录。
- **文件**：查看、编辑和对比，也能预览图片、PDF、Office 文件和压缩包。
- **GitHub**：Actions、PR、Issue 和 Wiki 在同一个窗口里。
- **AI 是可选的**：不接任何模型，演练、备份和看板照样能用。
- **两套界面**：玻璃（默认）和经典，在“设置 → 通用”里切换。都支持中文、英文和德文，可以选浅色、深色或跟随系统。

![经典界面：文件改动、差异和提交说明](docs/images/classic-changes-dark.png)

截图里的项目和名字都是编的。

## 安装

先装好 Git 2.45 或更新版本。从[发布页](https://github.com/OwOTeam/OwO-Git-Agent/releases/latest)下载对应的文件。

在 **64 位 Windows** 上，双击 `owo-git-agent-v<版本>-windows-setup.exe`，等进度走完，程序会自动打开。从“设置 → 应用 → 已安装的应用”卸载可以保留设置和数据。

SmartScreen 会提醒这是未签名的程序。确认来自上面的发布页后，点“更多信息 → 仍要运行”。开启 Smart App Control 的电脑会拦截这份未签名的安装程序，无法安装。

在 **64 位 Linux**（glibc 2.35 或更新，例如 Ubuntu 22.04）上，下载 `x86_64-unknown-linux-gnu.tar.gz` 结尾的压缩包，解压后在那个文件夹里运行：

```bash
./owo-git-agent install --shell window
```

再从系统菜单打开“OwO! Git Agent (Community)”，压缩包和解压的文件夹可以删掉。`window` 是自带的窗口，约占 320 MB；去掉 `--shell window` 就在浏览器里显示。

发布页里没有 Windows 安装程序的旧版本，用 `x86_64-pc-windows-msvc.zip` 压缩包：解压整个文件夹，在里面打开 PowerShell，运行 `.\owo-git-agent.exe install --shell window`。

更新、卸载和文件位置见[装好之后](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Install-and-Commands.zh#装好之后)，自己编译见[从源码构建](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Install-and-Commands.zh#从源码构建)。

## 五分钟上手

1. **添加项目**：第一次打开有引导，选一个文件夹，里面的 Git 项目会自动找出来，勾上就行。
2. **看改动，提交**：在“改动”里点文件看差异，暂存要的部分，写一句说明，点“提交”。
3. **合并之前先看结果**：在“分支与备份”里选一个分支，点合并，先看会变成什么样、有没有冲突，再决定。
4. **看智能体**：打开“看板 → 工位”，同意读取对话后，正在干活的 Claude Code 和 Codex 就坐在那里。
5. **让它们先问你**：在工位上打开“用 Git 之前先问我”。以后终端里的智能体要提交或推送，程序会弹窗等你同意。
6. **派一件小事**：到“看板 → 任务”里写一句要求，选好模型和权限再开始。做完看过改动，再决定要不要采用。

每一步的图文说明在[使用指南](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Getting-Started.zh)。

## 更多说明

| 想查什么 | 去哪里 |
| --- | --- |
| 怎么用，一步步来 | [使用指南](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Home.zh)、[常见问题](https://github.com/OwOTeam/OwO-Git-Agent/wiki/FAQ.zh) |
| 命令行、快捷键、更新和卸载、数据放在哪里 | [技术参考：安装、命令和数据](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Install-and-Commands.zh) |
| 子模块、工作目录、预演、签名、备份 | [技术参考：Git 操作](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Git.zh) |
| 能预览哪些格式、忽略规则 | [技术参考：文件和预览](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Files-and-Preview.zh) |
| GitHub 页面和 Wiki 同步 | [技术参考：GitHub 和 Wiki](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-GitHub-and-Wiki.zh) |
| 支持哪些模型、用量怎么算、MCP 市场 | [技术参考：AI 服务](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-AI.zh) |
| 任务的权限、保留额度、支持哪些智能体、技能包 | [技术参考：智能体](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Agents.zh) |
| 看板的标记和规则 | [技术参考：看板](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Board.zh) |
| 让构建和测试排队 | [技术参考：排队运行](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Queue.zh) |
| 哪些操作会联网、数据发给谁 | [隐私](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Privacy.zh) |
| 参与开发 | [设计](docs/DESIGN.md)、[接口](docs/API.md)、[决策记录](docs/adr/)、[变更记录](docs/CHANGELOG.md)、[开发约定](CLAUDE.md)、[给 Go 开发者的 Rust 导读](docs/guides/rust-for-go-developers.md) |

## 作者和许可

由 [OwOTeam](https://github.com/OwOTeam) 的 HanskiJay（[Tommy131](https://github.com/Tommy131)）开发。问题和建议可以在程序的“设置 → 反馈”里填写，也可以写邮件到 support@owoblog.com。喜欢的话，可以在“设置 → 关于”里加一颗星，加上以后有一个小惊喜。

**社区版（Community）**：免费、开源，许可是 [GNU AGPL 3.0](LICENSE) 加[附加条款](NOTICE)，Copyright 2026 OwOTeam。可以使用、修改和分发，也可以商用，条件是：

- **不能做成闭源**：分发改过的版本，或者放到网上给人用，都要用同样的许可向用户公开源代码。
- **保留出处**：保留版权声明，界面里写着“Based on OwO! Git Agent by OwOTeam”，并标明是改过的版本。换了名字也一样。
- **名称和标志不在许可范围内**：“OwO!”“OwO! Git Agent”“OwOTeam”和标志，只能用来如实说明出处。
- **不想公开源代码**：商业授权请联系 support@owoblog.com。
- 随程序分发的第三方内容各有许可，见[版权声明](docs/THIRD_PARTY.md)和程序里“设置 → 关于”的完整清单。
