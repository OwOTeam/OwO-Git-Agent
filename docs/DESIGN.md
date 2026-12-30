# OwO! Git Agent 设计

权威设计。需求来自 2026-12-23 的需求分析对话，以及 2026-12-24 的立项要求和“两套界面、三个系统”的追加要求。结构参照 IEEE 1016 和 ISO/IEC/IEEE 42010、29148，不宣称符合性认证。

## 1. 定位

这是在本机运行的 Git 客户端，解决四个日常问题。

1. 夜里屏幕太亮，可以切换浅色、深色或跟随系统。
2. 项目多了难找，可以在侧边栏分组和搜索。
3. 容易误移除项目，移除前先确认，之后可以撤销。
4. 冲突时难选 merge 或 rebase，可以先看两种操作的预演和冲突说明。

前期分析里的“上游影响分析”是后续方向，不在 1.0.0 内。

采纳的原则：关注点分离、依赖单向、模块化可插拔、幂等可重入、可复现、失败隔离、可观测、安全优先、最小权限、单一事实来源。

## 2. 平台与档位

| 项 | 选择 |
| --- | --- |
| 语言 | Rust 1.100.1（edition 2024）、TypeScript 7、React 19 |
| 平台 | 安装包只有 Linux（开发和日常使用）和 Windows（CI 上测试、构建、安装、启动和卸载；Windows 11 上实际试过安装、打开、签名密钥和任务栏）。macOS 的代码都在，可以从源码构建，但先不提供安装包（所有者 2026-12-26 定）：没有开发者账号，没签名的程序会被系统拦下，也没有人在 Mac 上试过。每次检查仍为它编译，CI 上的测试只在手动时跑 |
| 依赖的程序 | Git ≥ 2.45；独立窗口需要 Chromium 系浏览器 |
| 编码与换行 | UTF-8、LF |
| 档位 | B。只有一个开发者，所以有几处差异，见 `CLAUDE.md` |

## 3. 需求

### 功能

| 编号 | 需求 | 实现 | 测试 |
| --- | --- | --- | --- |
| FR-1 | 侧边栏分组、置顶、筛选、快速切换 | `logic/projects.ts`、`lib/filter.ts` | `projects.spec`、`lib.test` |
| FR-2 | 扫描文件夹、导入 Sublime Merge，写明找到几个、几个是新的；已经在列表里的只提醒，不算添加成功 | `store/scan.rs`、`store/sublime.rs`、`workspace/adding.rs`、`logic/adding.ts`、`features/Found.tsx`、`features/FolderField.tsx` | `daily.rs`、`adding.rs`、`projects.spec`、`adding.spec` |
| FR-3 | 移除前确认，可撤销，不删文件 | `logic/projects.ts`、`store/registry.rs` | `projects.spec`、`daily.rs` |
| FR-4 | 所有项目的状态一览 | `Workspace::summaries` | `daily.rs` |
| FR-5 | 后台 fetch，从不自动 pull | `workspace/fetching.rs` | 单元测试、`daily.rs` |
| FR-6 | 按文件或按段暂存、提交、放弃 | `git/change.rs`、`logic/changes.ts` | `daily.rs`、`work.spec` |
| FR-7 | 历史图、搜索、提交详情 | `git/inspect.rs`、`lib/graph.ts` | `lib.test`、`work.spec` |
| FR-8 | 分支、储藏、拉取、推送 | `git/branch.rs`、`git/sync.rs` | `daily.rs`、`work.spec` |
| FR-9 | 预演 merge 与 rebase 并推荐 | `git/integrate.rs`、`domain/advice.rs` | `integrate.rs`、`advice.rs` |
| FR-10 | 说明并解决冲突 | `git/conflict.rs`、`logic/conflicts.ts` | `integrate.rs`、`work.spec` |
| FR-11 | 操作前备份，可恢复 | `git/backup.rs` | `integrate.rs`、`daily.rs` |
| FR-12 | Claude、OpenAI、DeepSeek、本地模型，以及能起名字的自定义网关 | `engine/ai`、`workspace/providers.rs`、`logic/providers.ts` | `models.rs`（模拟服务器）、`gateway.rs`、`provider-kind.spec`、`work.spec` |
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
| FR-23 | 发现各 agent 的 skills，按全局或项目开关，显示开发者、用途、用法、触发方式 | `domain/skill.rs`、`engine/skills/` | `skills.rs`、`trust.spec`、`skills.spec` |
| FR-24 | 搜索 skills.sh，看过内容后安装 | `skills/market.rs` | `skills.rs`（模拟目录）、`trust.spec` |
| FR-25 | 在差异里直接修改未提交的内容，可撤销 | `domain/edit.rs`、`Git::edit_lines`、`logic/editing.ts`、`features/LineEditor` | `edit.rs`、`files.rs`、`files.spec` |
| FR-26 | Markdown 预览，标出改动，可切换原始代码 | `lib/markdown.ts`、`lib/align.ts`、`lib/words.ts` | `files.test`、`files.spec` |
| FR-27 | 图片、音频、视频、PDF 预览；图片和 PDF 可对比 | `git/content.rs`、`lib/formats.ts`、`lib/pdf.ts`、`features/preview` | `files.rs`、`files.spec` |
| FR-28 | draw.io 图按图形对比，并用文字列出改动 | `lib/drawio` | `files.test`、`files.spec` |
| FR-29 | 从本机的 Claude Code 和 Codex 对话归纳出项目看板，列出没做完和只提过的事 | `engine/talks`、`domain/board`、`workspace/board.rs`、`logic/board.ts` | `domain/board`、`board.rs`、`board.spec` |
| FR-30 | 记下新想法时提示以前是否提过或做过 | `board/lookup.rs`、`board/likeness.rs` | `lookup.rs`、`board.rs`、`board.spec` |
| FR-31 | 用本地或云端模型归纳看板，可撤销 | `board/question.rs`、`board/summary.rs` | `summary.rs`、`board.rs`（模拟服务器）、`board.spec` |
| FR-32 | Word、PowerPoint、Excel 按内容对比：改了哪个词、哪一页、哪个单元格 | `lib/office`、`features/preview/Office`、`features/preview/Sheets` | `office.test`、`office.spec` |
| FR-33 | 侧边栏显示当前项目的文件树，带图标和改动标记；打开文件查看，需要时修改 | `git/files.rs`、`lib/tree.ts`、`logic/files.ts`、`features/files` | `work.test`、`tree.spec` |
| FR-34 | 把项目里的文件夹或 GitHub 的 wiki 当作 wiki 阅读、编辑、提交、推送；链接可以通向项目里的其他文件 | `domain/wiki.rs`、`workspace/wiki.rs`、`lib/wiki.ts`、`logic/wiki.ts`、`features/wiki` | `wiki.rs`、`work.test`、`wiki.spec` |
| FR-35 | 在 GitHub 上新建仓库，可选择是否推送 | `github/repos.rs`、`workspace/hosting.rs`、`logic/hosting.ts` | `publishing.rs`（模拟 GitHub）、`hub.spec` |
| FR-36 | 查看 CI 的运行和日志，重跑、停止、手动启动 | `domain/workflow.rs`、`github/actions.rs`、`logic/runs.ts` | `hosting.rs`、`hub.spec` |
| FR-37 | 用标签发布版本：说明、草稿、附件 | `github/releases.rs`、`logic/releases.ts` | `hosting.rs`、`hub.spec` |
| FR-38 | Issue 和 PR：列出、新建、评论、关闭、合并 | `github/issues.rs`、`github/pulls.rs`、`logic/issues.ts`、`logic/pulls.ts` | `hosting.rs`、`hub.spec` |
| FR-40 | 侧边栏用文字区分冲突、已暂存、已修改、未跟踪、待推送、待拉取、分支未推送 | `Workspace::summaries`、`lib/projectState.ts`、`parts/ProjectStates` | `advanced.rs`、`looking.test`、`advanced.spec` |
| FR-41 | 提交详情分块显示，并列出指向它的全部分支和标签；经典界面里名称从不截断 | `git/past.rs`、`features/commit`、`parts/Labels` | `advanced.rs`、`advanced.spec` |
| FR-42 | 摘取、撤销、移回、整理未推送的提交；比较、文件历史、逐行作者、操作记录 | `git/rewrite.rs`、`git/past.rs`、`domain/tidy.rs`、`features/tools` | `advanced.rs`、`advanced.spec` |
| FR-43 | 管理远程仓库和远程分支 | `git/remote.rs`、`domain/remote.rs`、`features/tools/Remotes` | `advanced.rs`、`advanced.spec` |
| FR-44 | 项目、分组、分支、提交、文件、标签、储藏和卡片各有右键菜单 | `logic/menu.tsx`、`logic/menus.ts`、`features/ContextMenu` | `advanced.spec` |
| FR-45 | “改动”里的每个操作都再确认一次，可以关掉 | `logic/agree.ts` | `advanced.spec` |
| FR-46 | 从看板阅读对话，或在 Claude 里继续 | `talks/transcript.rs`、`workspace/talk.rs`、`features/tools/Talk` | `board.rs`、`feedback.spec` |
| FR-47 | 项目文件夹里的内嵌终端 | `engine/terminal.rs`、`workspace/terminals.rs`、`features/terminal` | `api.spec`、`feedback.spec` |
| FR-48 | 首次使用引导，可跳过，可重看：先放短片（FR-168），再添加项目，认位置可选 | `logic/guide.ts`、`features/guide` | `feedback.spec`、`film.spec` |
| FR-49 | 显示仓库是公开还是私有、属于谁 | `github/standing.rs`、`parts/Standing` | `standing.rs`、`feedback.spec`（模拟 GitHub） |
| FR-50 | 贡献者：每个人的提交、增删行数和时间分布；历史的切换按钮上写明各有多少 | `domain/contributors.rs`、`workspace/people.rs`、`lib/contributions.ts`、`logic/historyParts.ts`、`features/people`、`features/history` | `contributors.rs`、`counts.rs`、`looking.test`、`feedback.spec`、`counts.spec` |
| FR-51 | 显示代码的地方都按语言上色：差异、编辑、冲突、逐行作者、Markdown、AI 回答、skill | `lib/highlight.ts`、`lib/diffColours.ts`、`features/code.tsx` | `code.test`、`code.spec`、`ask.spec` |
| FR-52 | 把文件夹或文件拖进窗口，自动找到仓库并加入列表 | `lib/dropped.ts`、`logic/drop.ts`、`store/locate.rs`、`workspace/dropped.rs` | `locate.rs`、`ask.spec` |
| FR-53 | “问 AI”的回答按 Markdown 排版；每个项目保留对话，可重命名、归档、删除 | `workspace/chats`、`logic/assistant.ts`、`features/chats` | `chats.rs`、`api.spec`、`ask.spec` |
| FR-54 | 打开数据和设置所在的文件夹 | `api/settings.rs`、`features/Folders` | `api.spec`（不含真正打开） |
| FR-55 | 默认不读取任何对话。需要时弹窗询问一次，对所有项目生效，按 agent 分别决定；决定之后看板才显示分类，并说明读了什么 | `Workspace::scan_board`、`logic/talkSources.ts`、`features/board/TalkSources` | `board.rs`、`board.spec` |
| FR-56 | 看板的用法说明；把待办直接加到指定的栏 | `lib/boardMarks.ts`、`features/board` | `looking.test`、`board.spec` |
| FR-57 | 压缩包：列出文件，对比前后两个版本，点开其中的文件；有密码时询问 | `engine/archive`、`lib/archive.ts`、`lib/textDiff.ts`、`features/preview/Archive` | `archives.rs`、`archive.test`、`archive.spec` |
| FR-58 | 统计模型的用量，估算费用；可以自己填写价格 | `domain/prices.rs`、`domain/usage.rs`、`engine/ledger.rs`、`workspace/usage.rs`、`features/usage` | `prices.rs`、`usage.rs`、`usage.test`、`usage.spec` |
| FR-70 | 用量日历，点一天看当天的用量和额度变化 | `domain/credit.rs`、`engine/journal.rs`、`workspace/credit.rs`、`lib/calendar.ts`、`features/usage/Calendar`、`features/usage/Day` | `credit.rs`、`usage_day.rs`、`calendar.test`、`usage.spec` |
| FR-59 | 每个项目的“问 AI”可以单独选模型 | `RepoEntry.chat_model`、`logic/chatModel.ts`、`features/chats/ModelPicker` | `usage.rs`、`usage.spec` |
| FR-60 | 文件太大时写出大小、字节数和 MD5 | `engine/measure.rs`、`git/content.rs`、`features/files/TooLarge` | `files.rs`、`archives.rs`、`files.spec` |
| FR-61 | 额度监控：按密钥和币种显示每个云端服务商还剩多少，低于临界值时提醒 | `domain/quota.rs`、`ai/balance.rs`、`workspace/quota.rs`、`logic/quota.tsx`、`features/usage/Quotas` | `quota.rs`、`quota.test`、`usage.spec` |
| FR-62 | GitHub 首页可读默认 README、切换语言，并在切换后继续查找 | `domain/readme.rs`、`github/readme.rs`、`logic/readme.ts`、`features/github/Home` | `hosting.rs`、`readme.test`、`hub-readme.spec` |
| FR-63 | 自己的桌面窗口：标题栏、任务栏图标、单实例、记住大小；打不开时退回浏览器窗口 | `desktop/`、`app/desktop.rs`、`parts/WindowBar`、`lib/desktop.ts` | `rules.test`、`bridge.test`、`shell.spec`、`electron.spec`、`desktop.rs`、`opening.rs` |
| FR-64 | 托盘和系统通知，关闭窗口时询问一次 | `desktop/src/tray.ts`、`logic/desktop.tsx`、`lib/news.ts` | `news.test`、`shell.spec` |
| FR-66 | 看板读取项目里的 TODO、PLAN 等文件，可以选择文件、拖动归类、把方框勾回文件 | `domain/board/shelf.rs`、`domain/board/paper.rs`、`workspace/papers.rs`、`features/board/Papers` | `papers.rs`、`papers.spec` |
| FR-65 | 一个服务商可以存多个密钥，起别名，切换使用哪个；密钥环暂时读不到时照实说，不当作没有 | `store/secrets.rs`、`store/keyring.rs`、`workspace/keys.rs`、`logic/keys.ts`、`features/ProviderKeys`、`features/services/KeyUnread` | `keyring.rs`、`models.rs`、`quota.rs`、`providerKey.test`、`usage.spec`、`key-unread.spec` |
| FR-67 | 检查新版本，一键更新或自动更新，装不好就换回来 | `domain/release.rs`、`engine/update`、`workspace/updates.rs`、`app/update.rs`、`app/replace.rs`、`app/renew.rs`、`logic/update.tsx`、`lib/changelog.ts`、`lib/lastVersion.ts`、`features/UpdateSettings` | `updates.rs`、`app/tests/update.rs`、`changelog.test`、`lastVersion.test`、`updates.spec`、`opening.spec` |
| FR-68 | 登录电脑后自动在后台启动 | `app/install/autostart.rs`、`linux.rs`、`macos.rs`、`windows.rs` | `linux.rs`、`macos.rs`、`app/tests/update.rs`、`updates.spec`、`electron.spec` |
| FR-69 | 分析一个项目占用多少磁盘空间，是什么占的 | `domain/storage.rs`、`engine/space.rs`、`workspace/storage.rs`、`lib/storage.ts`、`logic/storage.ts`、`features/storage` | `domain/storage.rs`、`tests/storage.rs`、`storage.test`、`storage.spec` |
| FR-71 | 把任务交给 Claude Code 或 Codex：四种权限模式，可选 worktree，看过程、批准、追问、停止 | `domain/task.rs`、`engine/agents`、`workspace/tasks`、`logic/tasks.ts`、`features/tasks`、`parts/Dropped.tsx` | `tasks.rs`、`pushing.rs`、`tasks.spec` |
| FR-72 | 验收任务：看改动、在行上写意见退回、采用、整个撤回 | `git/snapshot.rs`、`git/inner.rs`、`git/submodule_loss.rs`、`workspace/tasks/result.rs`、`features/tasks/TaskView` | `snapshots.rs`、`tasks.rs`、`inner_repositories.rs`、`task_submodules.rs`、`tasks.spec`、`task-repositories.spec` |
| FR-73 | 智能体通过 MCP 使用本程序：状态、合并预演、冲突、看板、CI；用户自己开的 Claude Code 和 Codex 也能接上 | `workspace/tools.rs`、`workspace/connect.rs`、`app/api/mcp.rs`、`app/bridge.rs` | `tasks.rs`、`api/mcp.rs`、`tasks.spec` |
| FR-74 | 订阅账号的额度、提醒和用量；设置里把订阅和 API 密钥分开 | `domain/plan.rs`、`workspace/plans.rs`、`logic/plans.tsx`、`features/services`、`features/usage/Plans` | `plan.rs`、`tasks.rs`、`tasks.spec` |
| FR-75 | 智能体的 Git 操作先预演：动画对比执行前后，由用户决定；每种操作一个开关，另有总开关 | `domain/git_command.rs`、`domain/rehearsal.rs`、`git/rehearse`、`tasks/wishes.rs`、`app/guard.rs`、`features/rehearsal`、`lib/flip.ts` | `git_command`、`rehearsal`、`rehearse.rs`、`rehearsal.spec` |
| FR-76 | “问 AI”自己查文件、代码、历史和 CI；提议的 Git 操作先预演，同意后才执行；回答附上查过什么 | `ai/tools.rs`、`workspace/chats`、`domain/proposal.rs`、`features/chats/Looked`、`features/chats/Progress` | `asking.rs`、`proposal.rs`、`helpers.spec` |
| FR-77 | “问 AI”使用用户添加的 MCP 服务器，每个工具第一次用时询问 | `engine/mcp`、`workspace/servers/`、`features/mcp/ToolServers` | `asking_servers.rs`、`helpers.spec` |
| FR-78 | 选中几行让 AI 改，对比之后再用 | `domain/rewriting.rs`、`workspace/rewrite.rs`、`features/Rewrite` | `rewriting.rs`、`models.rs`、`helpers.spec` |
| FR-79 | 用 ChatGPT 账号登录，使用订阅额度；Codex 登录同一个账号时显示还剩多少 | `engine/chatgpt`、`workspace/chatgpt.rs`、`features/services/ChatGptAccount` | `chatgpt.rs`、`helpers.spec` |
| FR-80 | 从失败的 CI、Issue 和看板卡片直接交给智能体；做完后运行检查，没通过就退回再改 | `logic/handover.ts`、`workspace/tasks/check.rs` | `tasks.rs`、`helpers.spec` |
| FR-81 | “关于”页：简介、版本、仓库、开发者、许可证、技术栈和第三方组件 | `logic/about.ts`、`features/about`、`scripts/third_party.py` | `about.test`、`about.spec` |
| FR-82 | 内置的通用技能包：按项目询问，用链接装进项目或用户文件夹，有全局开关，随程序更新，改过的不覆盖 | `skills/work-with-owo-git-agent`、`domain/skill_pack.rs`、`skills/pack.rs`、`skills/pack_files.rs`、`git/hide.rs`、`workspace/skill_pack.rs`、`logic/skillPack.ts`、`features/pack` | `skill_pack.rs`（规则和文件各一份）、`skill_words.rs`、`pack.spec` |
| FR-83 | 点开大图：缩放、拖动、切换前后版本；影片也能放大 | `lib/zoom.ts`、`logic/zoom.ts`、`logic/largeView.tsx`、`features/preview/LargeView` | `zoom.test`、`large.spec` |
| FR-84 | 放不了的声音和影片交给系统播放器 | `domain/media.rs`、`git/content.rs`、`logic/playOutside.ts`、`features/preview/PlayOutside` | `media.rs`、`files.rs`、`media.test`、`large.spec` |
| FR-85 | 查看和修改忽略规则，忽略新的文件或整个文件夹，显示被忽略的文件和原因，停止跟踪规则管不到的文件 | `domain/ignore.rs`、`git/ignore.rs`、`git/rules.rs`、`lib/newRule.ts`、`logic/ignore.ts`、`logic/ignored.ts`、`features/ignore` | `domain/ignore.rs`、`tests/ignore.rs`、`work.test`、`ignore.spec` |
| FR-86 | 提交和推送之前查一遍密钥和密码，逐处决定；可选的 Git 钩子 | `domain/secrets`、`git/screen.rs`、`git/hook.rs`、`workspace/screening.rs`、`app/check.rs`、`logic/secrets.ts`、`logic/hook.ts`、`features/secrets` | `domain/secrets`、`tests/secrets.rs`、`secrets.spec`、`windows.spec` |
| FR-87 | 自己点的 Git 操作也先在副本里试一遍，把结果画在确认框里，同意后才执行；期间项目变了就重新演练 | `workspace/forecast`、`git/rehearse`、`api/forecast.rs`、`logic/rehearsed.ts`、`logic/pull.ts`、`logic/push.ts`、`features/rehearsal/ForecastView` | `tests/forecast.rs`、`rehearsal.test`、`forecast.spec` |
| FR-88 | 查全部历史里的密钥；推送过的马上告警，每天提醒，直到标为已更换；说明怎么处理 | `domain/leaks`、`git/leaks.rs`、`workspace/leaks`、`speak.rs`、`github/protection.rs`、`api/leaks.rs`、`logic/leaks.ts`、`features/leaks` | `domain/leaks`、`tests/leaks.rs`、`leaks.test`、`leaks.spec`、`shell.spec`、`windows.spec` |
| FR-89 | 用户允许后获取文档里的网络图片，只放在内存里，不访问用户自己的网络 | `domain/picture.rs`、`engine/pictures.rs`、`workspace/pictures.rs`、`api/pictures.rs`、`logic/onlinePictures.ts`、`features/preview/Blocks` | `domain/picture.rs`、`tests/pictures.rs`、`onlinePictures.test`、`online-pictures.spec`、`feedback.spec` |
| FR-90 | 看板的“待验收”和“归档”；拖到不能放的地方时说明原因；0.1.0 仍能读新版本写的看板 | `domain/board/rest.rs`、`domain/board/title.rs`、`workspace/board/files.rs`、`lib/places.ts`、`logic/cardDrag.ts`、`features/board/Archive`、`features/board/DropNote` | `rest.rs`、`merge.rs`、`board_files.rs`、`places.test`、`columns.spec` |
| FR-91 | 待办文件里早就做完的合成一张卡片，点开看每一条 | `domain/board/finished.rs`、`features/board/Finished` | `finished.rs`、`board_files.rs`、`columns.spec` |
| FR-92 | 给卡片手动贴标签，重新读取后还在；来自文件的可以写回那一行，写之前先看改动；点标签只看带它的 | `domain/board/labels.rs`、`domain/board/relabel.rs`、`workspace/cards.rs`、`workspace/papers.rs`、`logic/cardMarks.ts`、`features/board/CardMarks`、`features/board/CardLabels` | `labels.rs`、`relabel.rs`、`tests/cards.rs`、`marks.spec` |
| FR-93 | 感叹号表示重要程度；五种排序规则，能拖动和用键盘排；采用 AI 建议的顺序 | `domain/board/order.rs`、`domain/board/advice.rs`、`lib/dropPlace.ts`、`logic/boardOrder.ts`、`logic/cardDrag.ts` | `order.rs`、`advice.rs`、`tests/cards.rs`、`dropPlace.test`、`marks.spec` |
| FR-94 | 看板的查找：词和条件叠加，收起来的也找得到，可选在对话内容里找 | `domain/board/mention.rs`、`talks/mod.rs`、`lib/boardSearch.ts`、`logic/boardFinder.ts`、`features/board/FindCards` | `mention.rs`、`tests/cards.rs`、`boardSearch.test`、`marks.spec` |
| FR-95 | 看板的垃圾桶：分拣出没有得到回答的对话和旧副本，可以放回；用户看过清单并确认后永久删除对话文件 | `domain/board/trash.rs`、`talks/removal.rs`、`workspace/board/trash.rs`、`logic/boardTrash.ts`、`features/board/Trash` | `trash.rs`、`tests/trash.rs`、`trash.spec` |
| FR-96 | 对话卡片的标题说清是哪件事，带一两行说明；没做完的事写明来自哪个对话，点一下看到原话；用户改过的标题和说明不覆盖 | `domain/board/wording.rs`、`domain/board/heading.rs`、`domain/board/reply.rs`、`domain/board/given.rs`、`lib/talkSpot.ts`、`features/board/CardLine` | `wording.rs`、`heading.rs`、`reply.rs`、`given.rs`、`talkSpot.test`、`titles.spec` |
| FR-97 | 让 AI 起标题：选卡片，先看发给谁、发多少、大约多少钱，再逐条对照和修改，同意后才换，换了能撤销 | `domain/board/naming.rs`、`workspace/board/names.rs`、`logic/cardNames.ts`、`features/board/Naming` | `naming.rs`、`tests/names.rs`、`naming.spec` |
| FR-98 | 新任务可以写进项目的待办文件，写之前看到文件、分支和要加的行，可选马上只提交这个文件；本程序里的卡片可以移过去；卡片写明存在哪；写在别的分支上的有提示 | `domain/board/insertion.rs`、`domain/board/writing.rs`、`domain/board/away.rs`、`workspace/lists/`、`logic/storing.ts`、`features/board/Storing`、`features/board/CardPlace` | `insertion.rs`、`writing.rs`、`away.rs`、`tests/lists.rs`、`storing.spec` |
| FR-99 | 看得出每件事是谁在做：智能体、模型和对话；卡片能指定给某个对话，任务自动认领；按智能体、模型或对话筛选和分组 | `domain/board/claim.rs`、`workspace/board/claims.rs`、`lib/cardGroups.ts`、`lib/modelName.ts`、`logic/cardClaims.ts`、`features/board/CardWorkers` | `claim.rs`、`tests/claims.rs`、`cardGroups.test`、`claims.spec` |
| FR-105 | 每个标签写明是不是和服务器一致，列出服务器独有的，勾选后一起推送和取回；两边不一样的只说明，不移动 | `domain/remote_tag.rs`、`git/tag.rs`、`workspace/tags.rs`、`api/tags.rs`、`lib/tagSync.ts`、`logic/tags.ts`、`features/TagSync` | `domain/remote_tag.rs`、`tests/tags.rs`、`forecast.rs`、`tagSync.test`、`tag-sync.spec` |
| FR-106 | “这个提交包含的文件”和比较两个提交的结果可以按文件夹显示，每个文件夹写明里面改了几个文件，能逐个或全部收起，记住选过的视图 | `lib/tree.ts`、`logic/changedTree.ts`、`features/files/ChangedFiles`、`features/files/TreeLine` | `work.test`、`commit-folders.spec` |
| FR-124 | 重的命令排队，一次跑一个：按重要程度和最高响应比决定先后，等满两小时的优先，不依赖服务。界面上能看、插队、暂停、取消 | `domain/queue`、`engine/queue`、`app/queue.rs`、`app/api/queue.rs`、`logic/queue.ts`、`features/queue` | `domain/queue`、`engine/queue/tests.rs`、`app/tests/queue.rs`、`app/tests/queue_ends.rs`、`queue.spec` |
| FR-125 | 排队的命令：已经通过的不重做，空间不够先清理再等，分清是代码的问题还是别的原因 | `domain/queue` 的 `kind`、`record`、`space`、`surroundings`，`engine/queue` 的 `state`、`tools`、`builds`、`room`、`caches` | 同左，`app/tests/queue_results.rs` |
| FR-142 | 获取、拉取、推送、首次推送到 GitHub、推送标签、克隆 Wiki 和更新子模块共用进度卡片。中断的推送先确认服务器是否收到。时限从最后一次有动静算起。超过 1 秒出现卡片，获取、拉取和推送能缩小到按钮上 | `domain/transfer.rs`、`engine/transfer.rs`、`engine/tree.rs`、`git/live.rs`、`git/delivery.rs`、`git/fetch.rs`、`git/outgoing.rs`、`workspace/transfers.rs`、`api/transfers.rs`、`lib/transfers.ts`、`logic/transfers.tsx`、`transferWords.ts`、`syncButtons.ts`、`features/transfer/`、`parts/Ring.tsx` | `domain/transfer.rs`、`tests/transfers.rs`、`transfer_ends.rs`、`fetching.rs`、`transfers.test`、`transfer.spec`、`transfer-look.spec`、`transfer-rest.spec` |
| FR-115 | 看 GitHub 对一个分支有哪些要求：规则集和旧的分支保护，来自哪里、管不管自己、由谁来改；受保护的分支在列表里带标记 | `domain/branch_rules`、`github/rulesets.rs`、`github/classic.rs`、`workspace/branch_rules.rs`、`api/branch_rules.rs`、`lib/ruleWords.ts`、`logic/branchRules.ts`、`features/github/Rules`、`features/github/ProtectedMark` | `domain/branch_rules`、`tests/branch_rules.rs`、`ruleWords.test`、`branch-rules.spec` |
| FR-116 | 推送、删除远程分支、合并和变基之前，说 GitHub 的分支规则会不会挡、是哪一条；PR 不能合并时指出缺什么；被拒绝后给出 GitHub 写的原因 | `domain/branch_rules/ahead.rs`、`domain/pushed.rs`、`domain/failure.rs`、`git/arrival.rs`、`github/tag_rules.rs`、`workspace/forecast`、`lib/ruleWords.ts`、`logic/branchOff.ts`、`features/rehearsal/Obstacles`、`features/rehearsal/LaterPush` | `domain/branch_rules`、`domain/failure.rs`、`domain/pushed.rs`、`tests/branch_rules_ahead.rs`、`tests/older_rules_ahead.rs`、`tests/push_targets.rs`、`ruleWords.test`、`rules-ahead.spec` |
| FR-117 | 新建分支保护：推荐设置，逐项改，并排看现在和改后，同意才生效；会把自己挡在外面的先提醒 | `domain/branch_rules/wish.rs`、`github/ruleset_body.rs`、`github/ruleset_change.rs`、`workspace/rule_changes`、`logic/ruleChange.ts`、`lib/ruleTable.ts`、`features/github/RuleWindow` | `domain/branch_rules/wish.rs`、`github/ruleset_body.rs`、`tests/rule_changes.rs`、`ruleTable.test`、`rule-changes.spec` |
| FR-118 | 修改、停用、启用、删除规则集；不认识的规则原样保留；别人改过就先显示新的；能恢复成之前的内容 | 同上，加 `workspace/kept_rules.rs` | 同上 |
| FR-119 | 旧的分支保护：指出规则集里也有的要求，并打开网页上能转成规则集的那一页 | `domain/branch_rules/overlap.rs`、`features/github/Rules` | `domain/branch_rules/overlap.rs`、`rule-changes.spec` |
| FR-100 | 接管还没有 Git 的文件夹：先说明会发生什么，同意后才 `git init`；接着建议忽略规则，准备第一次提交 | `domain/takeover.rs`、`git/init.rs`、`workspace/takeover.rs`、`api/takeover.rs`、`logic/takeover.tsx`、`logic/openTab.ts`、`features/takeover` | `domain/takeover.rs`、`tests/takeover.rs`、`rules.test`、`takeover.spec`、`ask.spec` |
| FR-101 | 管理同一个仓库的其他工作目录（worktree）：列出、新建、切换过去、锁定、删除、清理不在了的 | `domain/worktree.rs`、`git/worktree.rs`、`workspace/trees`、`workspace/locks.rs`、`api/trees.rs`、`logic/trees.tsx`、`features/trees` | `domain/worktree.rs`、`tests/trees.rs`、`tests/trees_ending.rs`、`tests/trees_submodules.rs`、`trees.spec` |
| FR-102 | 看见子模块在哪个提交、该在哪个提交，下载和更新到项目记录的提交；提交时不会误退 | `domain/submodule`、`git/submodule.rs`、`workspace/submodules`、`api/submodules.rs`、`logic/submodules.ts`、`features/submodules` | `domain/submodule`、`tests/submodules.rs`、`tests/submodule_addresses.rs`、`tests/submodule_commits.rs`、`submodules.test`、`submodules.spec` |
| FR-103 | 看清子模块变了什么：历史、改动和预演里写明从哪个提交到哪个提交；推送前和任务结束前，说明子模块里有哪些内容还没推送 | `domain/submodule`、`git/submodule_commits.rs`、`git/submodule_loss.rs`、`git/rehearse/stage.rs`、`workspace/submodules/walk.rs`、`workspace/tasks/result.rs`、`features/submodules/StepView.tsx`、`features/rehearsal/SubmoduleFacts.tsx` | `domain/submodule`、`domain/diff`、`tests/submodule_steps.rs`、`tests/task_submodules.rs`、`tests/trees_submodules.rs`、`submodules.test`、`submodule-steps.spec` |
| FR-104 | 添加、移除子模块，改它的地址，换到服务器上最新的提交，都停在“已暂存”，由用户提交。把子模块当成项目打开；两边指向不同的提交时选一个 | `domain/submodule`、`git/submodule_edit.rs`、`git/submodule_conflict.rs`、`workspace/submodules/edit.rs`、`remove.rs`、`newest.rs`、`open.rs`、`logic/submoduleEdits.ts`、`submoduleOpen.ts`、`submoduleConflict.ts`、`lib/filter.ts`、`features/submodules` | `domain/submodule`、`tests/submodule_edits.rs`、`tests/submodule_projects.rs`、`tests/submodule_conflicts.rs`、`submodules.test`、`lib.test`、`submodule-edits.spec`、`submodule-projects.spec` |
| FR-122 | 看出谁在项目里做了什么：对话和子代理的状态、改过的文件、提交、清单、用量，以及谁派出了谁 | `domain/work`、`engine/talks/log`、`workspace/work.rs`、`app/api/work.rs`、`logic/conversations.ts`、`lib/actors.ts`、`features/board/Conversations.tsx`、`Conversation.tsx`、`TalkTiles.tsx`、`TalkMap.tsx`、`Bonds.tsx`、`MapLines.tsx`、`TreeMap.tsx`、`SharedMap.tsx`、`FreeMap.tsx`、`TalkTimeline.tsx` | `domain/work` 的单元测试、`talks/log` 的单元测试、`tests/work.rs`、`tests/bonds.rs`、`contract.rs`、`api.spec`、`actors.test`、`bonds.test`、`timeline.test`、`conversations.spec`、`talk-ways.spec` |
| FR-123 | 看出对话在后台做什么：命令和子代理有几个在跑、结果怎样、属于哪一类、用了多久；命令显示前遮住密钥；子代理排成树，能读它的对话 | `domain/work/apart.rs`、`category.rs`、`programs.rs`、`line.rs`、`workspace/work.rs`、`logic/conversations.ts`、`features/board/Background.tsx` | 各自的单元测试、`tests/beside.rs`、`contract.rs`、`api.spec`、`actors.test`、`conversations.spec` |
| FR-180 | Antigravity 一键接上本程序的 MCP 服务，并在“设置 → MCP”最上面集中管理本程序自己的服务、工具清单和复制命令；按项目装的技能包不把 Antigravity 列进去并提示装给所有项目 | `workspace/connect`（`connect.rs`、`connect/antigravity.rs`、`claude.rs`、`codex.rs`）、`skills/agents.rs`、`skills/pack.rs`、`skills/mod.rs`、`api/tasks.rs`、`logic/agentTools.ts`、`features/mcp/OwnServer.tsx`、`McpSettings.tsx`、`features/pack/PackTools.tsx`、`PackCard.tsx`、`PackWindow.tsx` | `connect/antigravity.rs`、`connect/codex.rs`、`tests/connect.rs`、`tests/skill_pack.rs`、`mcp-own.spec` |
| FR-179 | 新版 Codex 用脚本调用的命令、改的文件和 MCP 工具照样看得到，只算一次；后台的命令和 Claude Code 的一样列出来，旧版没写的照实说 | `talks/log/codex`、`talks/transcript/codex.rs`、`talks/codex.rs`、`workspace/work.rs`、`features/board/Background.tsx` | `log/codex/tests`、`script/tests.rs`、`when.rs`、`transcript.rs`、`tests/work.rs`、`conversations.spec` |
| FR-107 | 用量里本地模型单独一组，写明用时和速度；失败的请求按原因计数；分清智能体用的是订阅还是 API 密钥，用密钥的算出费用，分不清的写“未知” | `domain/usage.rs`、`engine/ledger.rs`、`agents/claude/count.rs`、`agents/codex/count.rs`、`features/usage/Groups` | `domain/usage/tests.rs`、`usage.rs`、`usage_agents.rs`、`usage.test`、`usage-groups.spec` |
| FR-126 | 看清项目用了哪些别人的包：直接用的和带进来的、版本、许可、是不是只在开发时用、安装时会不会运行脚本；没有写的是“未知”，不支持的和读不懂的写明原因。现在有 npm、pnpm、Yarn、Cargo、Go 和 Dart（含 Flutter） | `domain/packages`、`engine/packages`、`workspace/packages.rs`、`api/packages.rs`、`lib/packages.ts`、`logic/packages.ts`、`features/packages` | `domain/packages`、`engine/packages/tests`、`tests/packages.rs`、`tests/packages_more.rs`、`packages.test`、`packages.spec` |
| FR-128 | md 文件、GitHub 首页的 README 和 Wiki 直接显示 Mermaid 图和公式，写错的显示源码并说明错在哪里 | `lib/formulas.ts`、`lib/figures/`、`features/preview/figures.tsx`、`features/preview/Drawing.tsx`、`parts/useNear.ts` | `figures.test`、`figures.spec` |
| FR-129 | 工位：一眼看出今天谁在做什么、做到哪一步、后台每一项的结果；PM 在主位，它派出的对话和子代理围着它，最多 6 个，其余收成一行；每张桌子上立着一块按对话编号算出的多语言随机名牌，平面、立体和小卡片一致 | `domain/work/desks`、`workspace/desks.rs`、`app/api/work.rs`、`logic/desks.ts`、`logic/deskWords.ts`、`lib/desks.ts`、`lib/seats.ts`、`lib/nicknames.ts`、`features/desks` | `domain/work/desks/tests`、`tests/desks.rs`、`desks.test`、`nicknames.test`、`desks.spec`、`desk-names.spec` |
| FR-130 | 只有要用户处理的才标橙、才有编号；小卡片写着任务、最后的话、和 PM 的往来、分支和文件夹 | `domain/work/desks/needs.rs`、`domain/work/quotes.rs`、`features/desks/Needs.tsx`、`features/desks/DeskCard.tsx` | `desks/tests/around.rs`、`tests/desks.rs`、`desks.spec` |
| FR-131 | 时间轴看得到今天谁什么时候在做、什么时候派活和合并；拖动或回放，整页显示那一刻的样子 | `domain/work/desks/events.rs`、`merges.rs`、`git/past.rs`、`lib/deskTimes.ts`、`logic/replay.ts`、`features/desks/Times.tsx`、`TimesTall.tsx` | `desks/tests`、`desks.test`、`desks.spec` |
| FR-132 | 按读过的额度预测撑不撑得到重置，写明有多大把握；数据不够就说看不出来 | `domain/pace`、`workspace/paces.rs`、`lib/pace.ts` | `pace/tests.rs`、`tests/paces.rs`、`pace.test` |
| FR-133 | 额度平时收成一行；偏紧（黄）和会提前用完（红）时自己展开成曲线，每个账号一格 | `logic/pace.ts`、`features/paces` | `pace.test`、`paces.spec` |
| FR-134 | 会提前用完时倒数，每一档只提醒一次，看过就安静；不在工位时用一条提示说 | `logic/pace.ts` 的 `usePaces`、`PaceWarnings` | `paces.spec` |
| FR-143 | 跟随外部智能体：它们的钩子每一步说一声，本程序算出每个对话现在的状态。写进智能体的设置之前，列出文件和内容 | `domain/follow`、`engine/follow`、`skills/settings_file.rs`、`workspace/following.rs`、`workspace/hooks.rs`、`features/follow` | `domain/follow/tests.rs`、`following.rs`、`hook_switch.rs`、`app/tests/hook.rs`、`follow.spec` |
| FR-144 | 工位和对话马上显示智能体在做什么、是不是在等你；答过了由用户点“标为已回答” | `domain/work/desks/now.rs`、`desks/seated.rs`、`logic/follow.ts` | `desks/tests/now.rs`、`followed_desks.rs`、`followed_codex.rs`、`follow.spec` |
| FR-161 | 工位的立体版：一间能转动的办公室，一队一个办公区，新来的从门口走进来；条件不够时自动换平面版并说明原因 | `lib/floor`、`lib/solid.ts`、`logic/deskView.ts`、`logic/crews.ts`、`features/desks/solid`、`features/desks/DeskViews.tsx` | `floor.test`、`plates.test`、`solid.test`、`desks-solid.spec` |
| FR-145 | 一次问出哪些项目里有智能体在做、在等你、额度用完。画出来的部分见 FR-163 | `domain/work/desks/lamp.rs`、`domain/follow/live.rs`、`workspace/lamps.rs` | `desks/tests/now.rs`、`domain/follow/tests.rs`、`followed_desks.rs` |
| FR-110 | 显示哪个外部智能体正在使用本程序，列出它做了什么；“暂停外部智能体”马上生效，重启后也一样 | `domain/visits.rs`、`workspace/visits.rs`、`workspace/tools.rs`、`app/bridge.rs`、`api/mcp.rs`、`logic/visits.tsx`、`features/visits` | `domain/visits.rs`、`tests/visits.rs`、`bridge.rs`、`visits.spec` |
| FR-111 | 智能体能查历史（谁改的、哪个提交、为什么）和占用空间（多大、在哪里、哪些能重新生成），作者不带邮箱 | `workspace/lookups.rs`、`git/log.rs`、`domain/storage.rs`、`domain/redact.rs` | `tests/lookups.rs`、`asking.rs`、`storage.rs`、`redact.rs`、`skill_words.rs`、`visits.spec` |
| FR-112 | 询问装技能包时，可以顺便让 Claude Code 和 Codex 使用本程序的工具；“设置 → 技能包”里显示有没有接上，能接上和断开 | `workspace/connect.rs`、`logic/agentTools.ts`、`logic/skillPack.ts`、`features/pack/PackTools.tsx` | `tests/connect.rs`、`pack-tools.spec` |
| FR-113 | 外部的智能体能申请 Git 操作：用户看过预演再同意，由本程序执行；每次都问，最多等 10 分钟，能停掉某个智能体的申请 | `domain/requests.rs`、`domain/hidden.rs`、`workspace/proposals.rs`、`workspace/requests`、`workspace/connect.rs`、`app/bridge.rs`、`logic/requests.tsx`、`features/visits/RequestWindow.tsx` | `domain/requests.rs`、`hidden.rs`、`tests/requests`、`connect.rs`、`requests.spec` |
| FR-137 | “改动”里“未暂存”和“已暂存”各自能收起，两处一起切换成文件夹视图。文件夹能整个暂存、取消暂存和放弃；收起的部分看得出有冲突或选中的文件；提交区一直看得到 | `logic/changeLists.ts`、`logic/changedTree.ts`、`lib/folds.ts`、`lib/tree.ts`、`features/files/ChangeLists`、`ChangedFolders`、`FilesViews` | `work.test`、`change-folders.spec` |
| FR-138 | 关联图里的文件按文件夹合并，两百个文件也不用滚动；能在原地展开，点文件夹的名字列出全部文件，能查找，点一个去看它的改动；撞车的文件收起时也写出来 | `lib/sharedFolders.ts`、`logic/talkMap.ts`、`features/board/SharedMap`、`SharedFiles` | `sharedFolders.test`、`shared-folders.spec` |
| FR-139 | 派任务和接着说时选模型和思考档位；列表从智能体那里读，也能自己填；任务子页写明实际用的模型 | `domain/agent_model.rs`、`engine/agents/*/models.rs`、`workspace/agent_models.rs`、`features/tasks/ModelFields.tsx` | `agent_model.rs`、`tests/agent_models.rs`、`agentModels.test`、`agent-models.spec` |
| FR-140 | 模型和档位分三层：这一次、项目、全局，近的优先，并写明用的是哪一层；用不了时停下来说明，不换成别的 | `domain/agent_model.rs` 的 `decide` 和 `was_replaced`、`agents/claude/turn.rs`、`agents/codex/reading.rs`、`lib/agentModels.ts`、`lib/newest.ts`、`store/more.rs` | `tests/agent_models.rs`、`tests/older_files.rs`、`agentModels.test`、`agent-models.spec` |
| FR-141 | 写明 Claude Code 的套餐；套餐以外的 credits 写还剩多少或已用多少，用完会怎样；用 credits 付的按 API 价格计费 | `domain/plan.rs`、`agents/codex/limits.rs`、`agents/*/count.rs`、`logic/plans.tsx`、`features/usage/Plans.tsx` | `plan.rs`、`limits.rs`、`count.rs`、`tests/usage_agents.rs`、`agent-models.spec` |
| FR-148 | 别人只改了文件里那一行的标记，还是原来那张卡片：标签、重要程度、指定的对话、AI 建议和手动排的位置都在；Codex 的对话改了名，下次读取就看得到。只写进用户看到的那一行，说不准就不写。把状态写进标题和文件还没做 | `domain/board/same.rs`、`domain/board/lines.rs`、`domain/board/numbering.rs`、`domain/board/away.rs`、`domain/board/title.rs`、`talks/codex.rs` | `same.rs`、`away.rs`、`finished.rs`、`lines/tests.rs`、`tests/same_cards.rs`、`tests/two_windows.rs`、`tests/board_files.rs` |
| FR-178 | 待办文件或计划改了名、换了文件夹，卡片还是原来那些：标签、重要程度、指定的对话、改过的标题和手动排的位置都跟过去；原来读它的，改名后照样读。旧文件不见了、新文件里有同样的行才算，两个都在时不猜 | `domain/board/renamed.rs`、`domain/board/same.rs`、`workspace/board/renamed.rs` | `renamed/tests.rs`、`tests/renamed_lists.rs` |
| FR-162 | 给本程序加星：“关于”页一个按钮，登录后点一下就行；没登录时请用户去 GitHub 加星，并给出捐赠链接；用过一阵后自己问一次 | `github/star.rs`、`workspace/github.rs`、`logic/star.ts`、`lib/deeds.ts`、`features/about/Star.tsx` | `star.rs`（模拟 GitHub）、`deeds.test`、`star.spec` |
| FR-175 | 第一次加星以后，猫头鹰出来道谢：约两秒半，星星从按钮上跳起来，散开，最后一颗被它抱住，旁边写第几颗；以后立体办公室里留着一颗星和戴星星帽的猫头鹰，能在“关于”里收起来 | `workspace/keepsake.rs`、`lib/thanks.ts`、`lib/starShape.ts`、`lib/say.ts`、`logic/thanks.tsx`、`features/thanks`、`features/desks/solid/keepsake.ts` | `star.rs`（模拟 GitHub）、`thanks.test`、`star-thanks.spec`、`star-office.spec` |
| FR-165 | 社区版：每次打开时说明它免费、开源，改过再分发要公开源代码并保留出处；名称处处带 (Community) | `logic/opening.ts`、`features/guide/Opening.tsx`、`lib/version.ts`、`install/mod.rs`、`desktop/src/name.ts` | `looking.test`、`opening.spec`、`no-consoles.ps1` |
| FR-168 | 自动播放的引导：基础 7 章不超过 90 秒，进阶的自己挑；能暂停、手动、跳过、接着看，设置里能单看一章 | `lib/film.ts`、`lib/watched.ts`、`logic/film.ts`、`logic/chapters.ts`、`features/guide/film` | `film.test`、`film.spec` |
| FR-166 | MCP 服务器单独一页，“AI 服务”里留一行 | `features/mcp`、`logic/servers.ts` | `helpers.spec` |
| FR-167 | 在 GitHub 的 MCP 目录里搜索服务器，看过命令再添加，点了才运行；点了才检查新版本 | `domain/mcp_market`、`engine/mcp/market.rs`、`workspace/servers/`、`logic/mcpMarket.ts`、`features/mcp` | `mcp_market.rs`、`mcp_updates.rs`、`mcp_files.rs`（模拟目录）、`mcp.test`、`mcp.spec` |
| FR-164 | 在别处进行的对话（终端、桌面版、编辑器）也算进用量：单独一组，按天、模型、项目和程序；同一条回答只算一次，从这里派出的任务不重复算；要先得到读取对话的许可，只写走 API 大约多少钱，不算进费用和提醒 | `domain/usage/talks.rs`、`talks/used.rs`、`workspace/talk_usage`、`logic/talkUsage.ts`、`features/usage/Talks` | `usage/talks/tests.rs`、`tests/talk_usage.rs`、`tests/talk_usage_trouble.rs`、`talk-usage.spec` |
| FR-169 | 同一个对话分成几个文件时，处处都算一个：一张卡片，从头读到尾，整个一起删；回答在新的一份里都读得到的旧对话收进垃圾桶，别的分叉留在看板并写明从哪里分出去；删除会让别的对话丢掉开头时先写明；垃圾桶里有新的，看板上面说一次 | `domain/work/goes_on.rs`、`domain/work/changes.rs`、`domain/board/kin.rs`、`replaced.rs`、`joined.rs`、`beyond.rs`、`talks/removal/`、`talks/said.rs`、`features/board/Fork`、`features/board/TrashNews` | `goes_on.rs`、`kin/tests.rs`、`replaced/tests.rs`、`joined/tests.rs`、`tests/whole_talks.rs`、`tests/last_words.rs`、`numbering.test`、`whole-talks.spec` |
| FR-170 | 归档和删除分开：归档的对话单独一处，平时收起，只读，能找能取出，桌面版归档的也算；任何对话都能移到垃圾桶，文件不动，放回来和原来一样；垃圾桶分成“你删掉的”和“程序收走的”，各有全选；又接着用的自己回到看板 | `domain/board/binned.rs`、`archived.rs`、`talks/app.rs`、`workspace/at_work.rs`、`workspace/board/archive.rs`、`workspace/board/trash.rs`、`logic/talkArchive.ts`、`logic/talkMenu.ts`、`features/board/TalkArchive`、`features/board/MoreOf` | `binned/tests.rs`、`archived.rs`、`app.rs`、`tests/put_away.rs`、`trashGroups.test`、`put-away.spec` |
| FR-171 | 服务少占内存：开着“工位”页，内存一直在 400 MB 以下；几天没打开的项目不再占内存，回答和以前一个字不差 | `domain/work`（`Arc<Act>`）、`engine/one_thread.rs`、`workspace/from_records.rs`、`workspace/forgetting.rs`、`talks/unused.rs`、`desks/seen.rs` | `work/scene/tests.rs`、`work/whole/tests.rs`、`one_thread/tests.rs`、`talks/follow/tests.rs`、`shared_records.rs`、`scripts/measure_memory.py` |
| FR-173 | 外部智能体要用 Git 改东西时先停下，用户看过预演再放行；每个项目一个开关，默认关；没开着时放行，下次打开列出漏看的 | `domain/git_command/inline`、`domain/hold.rs`、`engine/hold`、`follow/entry/hold.rs`、`workspace/holding.rs`、`workspace/consents.rs`、`workspace/requests/deciding.rs`、`logic/holding.tsx`、`features/holding` | `inline/tests.rs`、`shell_words.rs`、`tests/holding.rs`、`holding_doubts.rs`、`hook_switch.rs`、`app/tests/hold.rs`、`hold_doubts.rs`、`hold.spec`、`hold-doubts.spec` |
| FR-163 | 侧边栏里看得出哪个项目正在被智能体开发：图标下面两盏小灯轮流亮，点一下到工位；等你决定是橙色问号，额度用完是灰色时钟；侧边栏收起、分组折叠后也看得到；关掉动效时一直亮着并写出来 | `lib/lamps.ts`、`lib/beat.ts`、`lib/appearance.ts`、`logic/lamps.tsx`、`logic/openDesks.ts`、`features/lamps` | `lamps.test`、`beat.test`、`lamps.spec`、`lamps-news.spec` |
| FR-174 | 一个项目从头到尾用了多少 token：外面的对话、从这里派出的任务和“问 AI”加在一起，同一条回答只算一次；总数和四种（新读取、写入缓存、输出、从缓存重读）写在一起，能按月、模型、智能体看，也能打开用得最多的十个对话；查得到的写“至少”，没有记录的时间另外估算或写“未知”；数过的一直留着；走 API 约多少钱单独一行 | `domain/usage/project.rs`、`domain/usage/earlier.rs`、`domain/usage/talks/in_project.rs`、`workspace/talk_usage/project.rs`、`logic/projectTokens.ts`、`features/usage/ProjectTokens` | `usage/project/tests.rs`、`usage/earlier.rs`、`tests/project_tokens.rs`、`tokens.test`、`project-tokens.spec` |
| FR-177 | 用量算得准：任务的对话在终端里接着说过以后，每一轮仍然只算自己的，终端里的那部分算在“外面的对话”。每一天按当天的时差分，夏天的不会因为冬天查看就差一天。看板上的对话和“外面的对话”对同一条回答给出同样的金额，不知道速度的都是“未知” | `agents/claude/count.rs`、`agents/claude/turn.rs`、`domain/usage/talks.rs`、`domain/zone.rs`、`engine/zone.rs`、`lib/calendar.ts` 的 `clock`、`domain/work/spent.rs`、`talks/thread.rs` | `count.rs`、`usage/talks/tests.rs`、`usage/project/tests.rs`、`tests/usage_agents.rs`、`tests/talk_usage.rs`、`zone.rs`（两处）、`tests/project_tokens.rs`、`calendar.test`、`talk-usage.spec`、`work/totals.rs`、`thread.rs`、`conversations.spec` |
| FR-172 | 点了以后不硬切：展开、收起、增删、换位置和切换都有平滑的过渡，下面的内容跟着移；打字、按键移动、拖动和自己刷新的不动；关掉动效时马上到位，内容一样 | `lib/byHand.ts`、`lib/unfold.ts`、`lib/flip.ts`、`lib/arrive.ts`、`parts/Unfold.tsx`、`parts/Gliding.tsx`、`parts/useBrings.ts` | `smooth.test`、`smooth.spec` |
| FR-176 | 看得出一个对话做没做完：不写标记也从记录里看出最后一轮是做完了、等你回答、还差几步、被停下还是失败，和工位说的一样；橙色只给现在轮到你的，关了或一天没动静的收起来；看不出来的照实写 | `domain/work/desks/mark.rs`、`outcome.rs`、`workspace/desks/seated.rs`、`workspace/work.rs`、`lib/outcome.ts`、`logic/outcome.ts`、`features/board/Presence.tsx`、`Tip.tsx`、`parts/useCard.ts` | `desks/tests/marks.rs`、`desks/tests/outcome.rs`、`tests/talk_outcome.rs`、`outcome.test`、`talk-outcome.spec` |
| FR-181 | 让智能体集中看到并管好几家的额度：只读工具 `quotas` 返回各家剩余、重置时刻、预测和保留线；设置里可为 5 小时和每周分别设留给自己的百分比；技能包新增 `references/quota.md` | `domain/plan.rs`、`domain/pace/outlook.rs`、`store/more.rs`、`workspace/plans.rs`、`workspace/quotas.rs`、`logic/plans.tsx`、`features/services/Subscriptions.tsx`、`skills/work-with-owo-git-agent/references/quota.md` | `plan.rs`、`more.rs`、`older_files.rs`、`quotas_tool.rs`、`skill_pack.rs`、`skill_words.rs`、`plan-keep.spec` |
| FR-182 | 查看文件、预览、差异、比较、文件历史、Wiki、GitHub 首页 README 和 CI 日志时都能用 `Ctrl+F`（macOS `⌘F`）查找；代码编辑器沿用自己的查找栏，其余用 CSS Custom Highlight API 标出，看板和终端不变 | `lib/textFind.ts`、`logic/find.tsx`、`logic/useFindBar.ts`、`logic/findPaint.ts`、`features/find/FindBar.tsx`、`features/find/find.css`、`features/files/FileView.tsx`、`CodeEditor.tsx`、`features/preview/Picture.tsx`、`Pdf.tsx`、`Media.tsx`、`Diagram.tsx`、`features/tools/Compare.tsx`、`FileStory.tsx`、`features/wiki/PageView.tsx`、`features/github/Home.tsx`、`Runs.tsx`、`glass/panes/ChangesPane.tsx`、`HistoryPane.tsx`、`classic/views/ChangesView.tsx`、`HistoryView.tsx` | `textFind.test`、`find.spec` |
| FR-183 | 命令都带颜色：申请和拦住 Git 时的弹窗、预演、任务、对话里读到的后台命令、排队、MCP 服务器、可复制的命令，以及回答和 README 里的命令 | `lib/commandColours.ts`、`features/code.tsx` 的 `Command`、`lib/codeBlocks.ts` | `commandColours.test`、`code.spec`、`requests.spec` |
| FR-184 | 长文件清单统一为列表或文件夹视图，可按路径搜索；搜索时批量停止跟踪、暂存和取消暂存只处理匹配项，并标明数量 | `features/files/PathList.tsx`、`PathSearch.tsx`、`ChangeLists.tsx`、`features/ignore/Rules.tsx`、`logic/changedTree.ts` | `pathLists.test`、`path-lists.spec` |
| FR-185 | 两套界面的文本框、对话正文和摘录显示代码与命令的颜色，保留原生输入行为 | `features/WritingField.tsx`、`features/code.tsx`、`lib/textCode.ts`、`lib/codeBlocks.ts`、`domain/board/leftover.rs` | `textCode.test`、`writing-colours.spec`、`ask.spec`、`board.spec` |
| FR-186 | 让 AI 写的内容切换页面或项目后接着写，随时能停；写提交说明时不能提交，也不能改动已暂存的内容 | `logic/writer.ts`、`features/WriteWithAi.tsx`、`logic/changes.ts`、`logic/conflicts.ts`、`logic/integration.ts` | `kept.spec` |
| FR-187 | 禁用当前不能执行的同步操作并说明原因，第一次推送可设置上游 | `logic/syncAvailability.ts`、`logic/sidebarMenus.ts`、`parts/usePress.ts`、`GET /status`、`GET /projects/summaries` | `no-upstream.spec` |
| FR-188 | “问 AI”按项目接着写，切走后写好或等同意时能从提示回到原对话，收回许可会停 | `logic/assistant.ts`、`logic/chatAnswers.ts`、`logic/openAssistant.ts`、`workspace/chats/answer.rs` | `chatAnswers.test`、`ask-goes-on.spec`、`kept.spec`、`api.spec` |
| FR-189 | 设置默认终端，或在新建时临时选择本机已安装的 shell。标签显示实际启动的程序，默认程序卸载后回退并提示 | `engine/terminal/shells`、`workspace/terminals.rs`、`store/more.rs`、`logic/terminals.ts`、`features/terminal` | `shells/tests.rs`、`tests/choose_shell.rs`、`older_files.rs`、`choose-shell.spec` |
| FR-190 | 一次写几件，排好先后，按顺序派给各个智能体（引擎和接口，页面待做） | 5.149、`domain/batch/`、`workspace/batches/`、`workspace/relay/later.rs`、`app/src/api/batches.rs`、`web/src/api/batches.ts` | `domain/batch/tests.rs`、`workspace/batches/tests.rs`、`engine/tests/batches.rs`、`task_stops.rs`、`older_files.rs`、`api.spec` |
| FR-197 | “任务”移到看板，读对话的许可不影响派发或验收，入口显示待处理数 | 5.138、`logic/boardParts.ts`、`logic/handover.ts`、`features/tasks/TasksView.tsx` | `tasks-in-board.spec`、`tasks.spec` |
| FR-198 | 设置里的反馈按模板预览，用自己的 GitHub 账号公开提交到本项目的 Issue | `domain/feedback.rs`、`workspace/feedback.rs`、`github/feedback.rs`、`logic/feedback.ts`、`features/Feedback.tsx` | `feedback.rs`（单元和模拟 GitHub）、`feedback-entry.spec` |
| FR-199 | 外部智能体读取项目内容前先检查读许可，新增项目时可选，在设置里管理读许可和派活许可 | 5.140、`workspace/requests/reads.rs`、`workspace/tools.rs`、`logic/requests.tsx`、`logic/addedConsent.ts`、`features/Permissions.tsx` | `read_consent.rs`、`read-consent.spec`、`added-consent.spec`、`permissions.test` |
| FR-201 | 托盘右键查看等回答的工位、正在做的事和订阅额度，点击直达工位或用量 | 5.29、`domain/work/desks/lamp.rs`、`logic/tray.ts`、`logic/desktop.tsx`、`desktop/src/tray.ts` | `web/tests/tray.test.ts`、`desktop/tests/rules.test.ts`、`desktop/tests/bridge.test.ts`、`shell.spec`、`electron.spec` |
| FR-202 | 到了用户保留的订阅额度，暂停派活和已接入的外部终端命令，可只提醒或临时放行（5.141） | `domain/plan.rs`、`workspace/reserve.rs`、`workspace/plans/refresh.rs`、`workspace/tasks/turn.rs`、`hold/reserve.rs`、`logic/reserve.ts`、`features/Reserve.tsx` | `reserves.rs`、`hook_switch.rs`、`hold/program/reserve_tests.rs`、`reserve.test`、`reserve.spec` |
| FR-203 | 同项目的智能体互看对话、向副本问一句，默认首次询问，按量或计费不明的提问逐次确认 | 5.142、`workspace/tools/conversations.rs`、`workspace/requests/reads/sharing.rs`、`workspace/shared_talks.rs`、`workspace/asks/`、`features/TalkSharing.tsx` | `talk_consent.rs`、`shared_talks.rs`、`older_files.rs`、`ask_talk.rs`、`permissions.test`、`agentRequests.test`、`talk-consent.spec`、`ask-talk.spec` |
| FR-204 | 预演少复制文件并可选临时目录 | 5.143，待做 | 见 [待办](TODO.md) |
| FR-205 | 用 API 或本地模型派任务 | 5.144、`ai/relay`、`workspace/relay`、`app/src/relay.rs`、`features/tasks` | `engine/tests/relay.rs`、`app/tests/task_routes.rs`、`app/tests/real_routes.rs`、`web/e2e/task-models.spec.ts`、`web/e2e/agent-models.spec.ts` |
| FR-206 | 公开的产品网站 | 5.145、`website/`、`.github/workflows/website.yml` | `website/scripts/site.test.mjs` |
| FR-207 | 任务中的命令显示和失败输出 | 5.146、`domain/task/command.rs`、`workspace/tasks/live/reports.rs`、`features/tasks/TaskView.tsx` | `task_commands.rs`、`older_files.rs`、`taskCommands.test.ts`、`task-commands.spec.ts` |
| FR-208 | Windows 上双击安装并自动打开，从系统设置卸载 | 5.147、`app/src/renew.rs`、`app/src/install/windows.rs`、`app/src/bin/owo-git-agent-start.rs`、`scripts/windows/setup.iss` | `app/tests/update.rs`、`domain/src/opening.rs`、`scripts/windows/no-consoles.ps1`、`website/scripts/site.test.mjs` |
| FR-209 | “问 AI”显示对话上下文占用 | 5.148、`workspace/chats/context.rs`、`ai/context_limit.rs`、`features/chats/ContextMeter.tsx` | `ask_context.rs`、`chat_context_limits.rs`、`older_files.rs`、`ask-context.spec.ts` |

编号 FR-39 和章节 5.19 没有使用过，不补。

### 质量

按 ISO/IEC 25010 的特性归类。数字测于 2026-12-24，20 线程桌面机，11 个真实仓库。

| 编号 | 特性 | 要求 | 现状 |
| --- | --- | --- | --- |
| NFR-1 | 性能效率：时间 | 启动 ≤ 1 秒；11 个仓库的状态 ≤ 500 毫秒；预演 ≤ 1 秒 | 20 毫秒；32 毫秒；47 到 77 毫秒（均为一侧没有新提交的情况） |
| NFR-2 | 性能效率：资源 | 服务内存 ≤ 100 MB；读着一个有 1.3 GB 对话的项目、开着“工位”时 ≤ 400 MB（5.124） | 23 MB；后一项最多 281 MB（1.0.0 的 `e04d3263`，2026-12-27，`scripts/measure_memory.py`，Linux） |
| NFR-3 | 可靠性：容错、可恢复 | 查看不改变仓库；改动可撤回；关窗口或断线不中断、不重复 Git 操作；加载被中断时自己恢复，不留空白（5.18） | 有自动测试；真实仓库前后比对一致 |
| NFR-4 | 信息安全：保密、真实性 | 只有本机已登录的窗口能访问；密钥不出现在接口和日志里 | 有自动测试 |
| NFR-5 | 交互能力：可访问 | WCAG 2.2 AA；320 到 1920px 不横向溢出；200% 字号可用；能只用键盘 | 自动检查通过；没有做读屏软件人工测试 |
| NFR-6 | 可维护性：模块化、易测试 | 依赖方向、文件不超过 400 行、契约与代码一致 | `check_layers.py`、`contract.rs` 每次检查 |
| NFR-7 | 灵活性：可安装、可适应 | 三个系统一条命令安装，不要管理员权限 | Linux 已验证；Windows 由 CI 验证；macOS 手动跑 CI 时验证 |
| NFR-8 | 兼容性：互操作 | Git 的钩子、凭据、签名和命令行表现一致 | 由调用 `git` 保证（ADR-0002） |

## 4. 结构

```
 界面 glass/ ─┐
              ├─► features/ ─► logic/ ─► api/、lib/ ─ HTTP ─┐
 界面 classic/┘   共用面板     共用行为        / NDJSON     │
 命令行 ────────────────────────────────────────────────────┤
                                                            ▼
 crates/app      接口、访问控制、日志、安装、内嵌界面、启动窗口 ─► desktop/（独立的程序，只有窗口）
      │
      ▼
 crates/engine   workspace（用例） → git、store、ai；gpg、github、skills、talks、archive、terminal、ledger、journal、measure、space、packages、queue、update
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
- 加一套界面 = 加一个文件夹，再在 `interfaces.ts` 加一行。加一家模型 = 在 `ai/catalog.rs` 加一行。不是人人都能用到的那种标上 `private`：保存过它的设置才会列出来，已经在用的人不受影响。

## 5. 关键机制

### 5.1 预演（FR-9）

1. `git merge-tree --write-tree` 在内存里合并，得到冲突文件。当前提交和结果树的差异就是合入要改的文件。快进直接用来源提交，分叉时按需在临时目录重做合入，读取单个文件的差异。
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

- 中止前只在真有解决过的冲突时才说会丢失（`Operation.resolved`）。Git 自己合好的文件也在暂存区，所以不看暂存区，看 `git ls-files --resolve-undo`；变基过了第一步就当作有。
- 以工作区里的文件为准，解析冲突标记；共同祖先用 `git merge-file --zdiff3` 另外生成，再按内容对应。
- 子模块的冲突只关系到记录哪个提交，没有文件可选（`git/submodule_conflict.rs`）：直接把选中那一边的提交写进暂存区。不能用 `git checkout --theirs`，它对子模块什么都不做却返回成功，随后的 `git add` 记下的是文件夹里正好停着的提交。选了已经移除它的那一边时，文件夹原样留在硬盘上。
  - 界面写出两边各是哪个提交、各有哪些对方没有的提交（`SubmoduleSides`、`SubmoduleConflict.tsx`）。一边包含另一边时说明选它什么都不会少。本机没有这些提交就写“比不出来”，不猜。
  - 两边都想要时，去子模块里合并，再回来选“用现在打开的”（`as_is`）。文件夹里打开的提交算进 `version`，中途变了就返回 `file_changed`，不会记下用户没看过的提交。
  - `.gitmodules` 里的那一段跟着选择走：留下子模块的那一边有、这边没有时抄过来，移除时一起删掉。否则会留下没有地址的子模块。
- 两边用角色描述（`SideRole`），界面标为 A 和 B。
- 保存时比对文件指纹，文件被别处改过就拒绝；仍有标记也拒绝。
- 结果框里手写和选用 A、B 共用一份撤销记录，每段各自撤销。
- 完成合并、继续变基或摘取前，引擎从索引的解决记录和 `MERGE_MSG` 找出解决后又有未暂存改动的文件。预演先返回文件清单和版本，默认返回检查。选了暂存这些文件或只用暂存区后再预演，执行前复核版本。
- 合并说明从 `MERGE_MSG` 的标题开始，和普通提交草稿分开保存。预演和完成合并用同一份说明，完成或中止后清掉合并草稿。变基和摘取沿用原提交说明。
- AI 建议里“用 A / 用 B / 两者”的文字取自文件，不取自模型；自定义文字会还原被遮盖的机密，并统一换行符。

### 5.3 安全网（FR-11）

备份是 `refs/owo-backup/<毫秒时间>/<操作>/<分支>`，保留最近 100 个。恢复用 `git reset --keep`，不会覆盖未提交的改动，恢复前先再备份一次。放弃改动前用 `git stash create` 保存；未跟踪的文件移到 `.git/owo-trash/`，不会自动清理。

最近 20 份备份按第一父提交列文件和增减行数，已删的储藏另列第三父提交里的未跟踪文件。需要移回另一个已有分支时，先确认切换，保留选中的备份，恢复要再确认。

### 5.4 并发

- 每个仓库一把写锁，另有一把远程锁，卡住的服务器不会挡住提交。
- 写请求在独立任务里执行，窗口关闭不影响。
- 后台获取失败后等待时间翻倍，最长一天。

### 5.5 发给模型的内容

依次经过：项目许可（`AiPolicy`）→ 去掉敏感文件 → 遮盖密钥和密码（规则见 5.51）→ 按长度截断并注明。是否“本地”由地址决定，不由提供商名称决定。仓库内容在提示词里标为数据。“问 AI”的模型有工具，但自带的只读，会改动的要用户逐个同意，见 5.44。以上只管本程序自己发送的内容。交给智能体的任务不经过这几步，有单独的许可，见 5.39。

模型的回复由 `ai/reply.rs` 按 schema 解析，再由 `domain/prompt.rs` 对照文件核对。

### 5.6 服务的启动和停止

- `open` 先问端口上有没有服务；没有就另起一个独立进程，等它能回答再打开窗口。
- 停止时先不接新请求，结束终端、智能体和检查命令（连同它们启动的程序），收回还没回答的提问；没写完的回答最多等 10 秒。再等进行中的 Git 操作，最长 60 秒，然后写完日志退出。用户在“问 AI”里同意的 Git 命令也算进行中（`Workspace::changes`）。
- 端口被别的程序占用时报错退出，不换端口：换了以后已打开的窗口会找不到服务。

### 5.7 接口约定（ADR-0007）

错误码分段、统一错误结构、`Idempotency-Key`、游标分页、UTC 时间，写在 [API.md](API.md)。界面发出的每个改动都带键，连接中断时自动重发一次；读取不改变任何东西，不带键也重发一次。

### 5.8 日志

每个请求有编号，错误里显示同一个编号。日志每天一个 JSONL 文件，保留 7 个，记录：请求结果和用时、每条 Git 命令的名称和用时、模型的名称、用时和错误码、对 GitHub、skills.sh 和 MCP 目录的请求的状态码和用时（不记搜的词）。不记录：API 密钥、GitHub 令牌、GPG 密钥和口令、提交说明、代码、提示词、完整的命令参数。令牌一项由 `api.spec` 检查。程序内部崩溃时，只记代码的位置和源代码里写死的话（`logging.rs` 的 `reason`）：拼出来的话可能带着正在读的内容，例如对话。返回给界面的错误也只写“中断了”，不带那句话（`EngineError::broken`）。查看类请求每几秒一次，只在 `debug` 级别记录。

没有指标和链路追踪：只有一个进程、一个用户，日志已经够用。

### 5.9 签名（FR-20 到 FR-22）

- 有没有签名从对象内容判断，不看 `%G?`：没有配置信任列表时，Git 会把 SSH 签名也报成“没有”。
- 签名在列表显示之后才检查，分 4 路并行。显示顺序：内容损坏或密钥吊销 → GitHub 的结论 → 本机的结论。只向 GitHub 询问有签名的对象，Verified 的结论在内存里记住。
- 推送未签名的标签由服务端拦下（`tag_unsigned`），界面确认后才带 `allow_unsigned` 重发，所以两套界面和其他调用者都绕不过提醒。
- 已推送的标签不再提供“签名”，因为那会换成另一个对象。标签和服务器的比较见 5.69。
- 私钥和口令不经过本程序：密钥由 GnuPG 保存，口令由它自己的窗口询问。
- 用的是 Git 会用的那个 GnuPG：先看 `gpg.program`，没有就用 `gpg`。Windows 上再问 Git 它在哪（`Git::finds_program`），因为 Git for Windows 自带一份，只有 Git 自己知道位置；另装的 Gpg4win 有自己的密钥，两边不通用。 启动它时把它所在的文件夹放在 `PATH` 最前面（`gpg.rs` 的 `with_own_folder`）：全新的 GnuPG 要用另一个文件夹里的 `keyboxd`，而它的运行库只在 `gpg` 旁边，找不到就一把密钥也列不出、建不了。
- 项目自己的 Git 设置优先于全局设置。这时提交框会说明，并可单独为该项目开启。
- 登录 GitHub 借用 `gh`（ADR-0008），只多要 `write:gpg_key` 一项权限；也可以使用令牌，保存在密钥环。令牌读不到时返回 `key_unreadable`，不显示成未登录，也不改用 `gh` 的登录：那可能是另一个账号（5.36）。

### 5.10 图标（FR-19）

只看已跟踪的文件，按文件名打分。同一设计的不同尺寸和深浅版本算一个；剩下多个设计时才询问，“以后再说”到下次启动前有效。图片只能从项目文件夹内读取，不跟随指向外部的链接，上限 1 MB。语言图标来自 `material-icon-theme`（MIT），打包进程序。

### 5.11 Skills（FR-23、FR-24）

| agent | 全局开关 | 项目开关 | 写入的文件 |
| --- | --- | --- | --- |
| Claude Code | 有 | 有 | `~/.claude/settings.json`；项目写 `.claude/settings.local.json` |
| Codex | 有 | 官方没有 | `~/.codex/config.toml` |
| GitHub Copilot CLI | 有 | 只能关，不能单独开 | `~/.copilot/settings.json`、`.github/copilot/settings.json` |
| Gemini CLI | 有 | 只能关，不能单独开 | `~/.gemini/settings.json`、`.gemini/settings.json` |
| Antigravity | 有 | 只能关，不能单独开 | `~/.gemini/config/skills.json`、`.agents/skills.json`（会进 Git） |
| Grok | 有 | 官方没有 | `~/.grok/config.toml` |
| Cursor、OpenCode | 不提供 | 不提供 | Cursor 没有公开的开关；OpenCode 的文件带注释，改写会丢失 |

依据是 2026-12-24 查阅的官方文档和源码（Antigravity 为 2026-12-27），对应表在 `skills/agents.rs`。

- Gemini CLI 和 Antigravity 共用 `~/.gemini`，因此 `installed` 按各自独有的文件或文件夹判断（`signs`）：Gemini CLI 看 `.gemini/settings.json`、`.gemini/oauth_creds.json`、`.gemini/google_accounts.json`、`.gemini/trustedFolders.json`、`.gemini/skills`（Antigravity 不读它）；Antigravity 看 `.gemini/config`、`.gemini/antigravity`、`.gemini/antigravity-cli`。
- Antigravity 的开关只读写 `skills.json` 顶层的 `exclude`（`entries`、`inherits` 等其他内容一字不动）；只扫描桌面版和命令行版共用的 `.gemini/config/skills` 与 `.agents/skills`，命令行版自己文件夹里的技能不列也不管。按项目开关写 `.agents/skills.json`，它会进 Git 并影响其他人，界面在开关行下方沿用说明文字（`aria-describedby`）提醒。2026-12-27 用真的 `agy` 1.6.4 核对：项目里指向项目外面的链接 Antigravity 不列出也不提示，全局 `~/.agents/skills` 里的链接能看到。因此 `Agent::follows_outside_project_links` 对 Antigravity 为假：按项目安装通用技能包时不含 Antigravity，并在界面提示“装给所有项目，Antigravity 才看得到”；技能页里项目文件夹中指向项目外面的链接也不算 Antigravity 的；装给所有项目时仍共用 `~/.agents/skills` 里的链接。
- 这些文件属于用户：只改一个条目，其余内容、顺序和权限不变；读不懂的文件不写。JSON 不重新排版，只改原文里的那一处（`skills/patch.rs`，和 5.104 的钩子共用）。关掉时新加的那一组，打开时一起去掉；原来就空着的一组留在原处，判断方法是再关一次，看写出来的和现在是不是一样（`skills/switch/write.rs` 的 `without`）。所以关掉再打开，文件一字不差。TOML 也一样（`skills/patch/toml.rs`）：`toml_edit` 会把 CRLF 写成 LF、给最后一行补上换行，所以只从它写出来的内容里取有变化的那几行，其余用原文；没有变化就不写。有三种情况做不到一字不差，内容相同：原来就有一组空的 `"skillOverrides": {}`，而且样子和位置与新加的一样，打开时会一起去掉；`{ }` 会变成 `{}`；原来没有文件的，会留下一个空的（JSON 里是 `{}`）。
- 安装前显示全部文件、指令和各家扫描结论。内容在查看后有变化就拒绝安装（`skill_changed`）；不覆盖同名文件夹，不运行任何脚本，也不设可执行权限。
- 一个 skill 的各个 agent 开关并排，放不下才换行。不能开关的原因和按项目写入 Git 共享文件的提醒写在这一排下面，几个 agent 原因或提醒相同时只写一次，读屏软件在开关上就能读到。
- 选择项目用 `features/ProjectSelect.tsx`：每项带项目的标志。它仍是普通的 `<select>`，列表由样式画（`appearance: base-select`）；不支持的浏览器只显示名称。
- 能选也能自己写的输入框用 `parts/PickField.tsx`（模型名、项目的分组），不用浏览器的 `<datalist>`：在自己的窗口（Electron）里，它把所有行都画出来，不能滚动，伸出窗口的选不到。打开时列出全部，打字才按词筛选；下面放不下就往上开，高度不超过窗口；Esc 和点别处只关列表。
- skills.sh 的搜索和下载接口没有列入它的公开文档，可能变化（ADR-0009）。

### 5.12 就地编辑（FR-25）

- 请求里带着用户看到的旧行、新行和起始行号。旧行和文件里的不一致就拒绝（`file_changed`），所以不会覆盖别处的修改；撤销就是把新旧两组对调再发一次。
- 只替换真正变化的行，其余字节不动：保留 CRLF、混合换行和结尾没有换行的情况。不是 UTF-8 的文件不能编辑。
- 保存还没返回时可以接着打字：返回以后，多打的那部分留在输入框里，仍是“未保存”。选了“保留我的”以后，要先读完别人的版本才能保存，否则会再被拒绝一次。
- 编辑期间差异保持不动，后台刷新不会打断输入。没保存的内容在切换文件和视图时保留，关闭窗口后丢失。
- 已暂存的一侧只有在工作区内容相同时才能编辑；保存后的修改是未暂存的，界面会说明。
- 不跟随符号链接，否则会改到项目外面的文件。
- 颜色由输入框后面的一层显示：输入框的字透明，两层的文字、字体和位置完全相同，由测试比对。输入时每个字母都要重新上色，所以超过 6 万个字符就按普通文字显示，并写明原因。

### 5.13 预览和对比（FR-26 到 FR-28、FR-32、FR-83、FR-84、FR-89、FR-128）

选型和安全规则见 ADR-0010。差异带有 `version`，任何一侧变化它就变，预览据此决定是否重新读取。

| 内容 | 怎样对比 |
| --- | --- |
| Markdown | 按段落、列表项和表格对齐，成对的段落再标出不同的词（中文也按词） |
| 图片、SVG | 并排、滑动、差异（相同处为黑色） |
| draw.io | 按图形编号比较文字、位置、大小、样式、连接、走线、分组。只是滚动过画布或重新保存，不算改动。前后两张图使用同一个画框 |
| PDF | 把每一页画成小图求指纹再对齐，所以中间插入一页不会让后面全部显示为有变化。最多比较 200 页 |
| Word | 正文、页眉页脚、脚注和批注各成一段，段落的对比方式和 Markdown 相同。列表编号按文件里的规则算出，但不参与比较，所以插入一项不会让后面都算改动。修订记录按全部接受显示 |
| PowerPoint | 先按内容给幻灯片配对，再对比每页的文字、表格、图片、图表数值和备注。页的编号只在没有被重排时才采信，因为有些程序每次保存都重新编号。能认出移动过的页和只改了外观的页 |
| Excel | 先对齐列，再对齐行，最后比较单元格。公式先换算到新的位置再比较，所以插入行列不算改动。公式没变、只是结果变了的标为“计算结果” |
| 音频、视频 | 只能分别播放，不做对比。放不了时可以交给系统播放器 |
| 太大的文件 | 不显示内容，只写大小和 MD5（5.33） |

选型理由见 ADR-0012。文字的对齐先找相同的部分，剩下的按相似度配对（`lib/align.ts`），所以在修改过的段落前面插入新段落也不会配错。列表很长时先用只出现一次的内容分段，2 万行的表格也能在几秒内对比完。

**放大看（FR-83）**

- 图片、SVG、draw.io 图、PDF 页，以及 Markdown、README 和 wiki 里的图片，点一下就占满窗口。小于 48px 的图标和带链接的图片不能点开：前者没有必要，后者点了应该去链接的地方。
- 打开时整张可见，不放大超过原尺寸；矢量图没有原尺寸，直接铺满。最多放大到 8 倍。滚轮以指针所在的位置为中心，另有双指、双击、按钮和键盘（`+`、`-`、`0`、方向键）。
- 有前后两个版本时可以切换，位置和倍数不变，所以看得出哪里动了。两张图都已画好，只切换显示。
- 点图片以外的地方、右上角的 × 或 Esc 关闭，焦点回到点开的地方。按住拖动后松手不算点击。
- 影片放大后从同一时刻接着播，关闭时把时刻带回来。同一时间只有一个在播。声音没有画面，不提供放大。
- 用的是浏览器自带的模态窗口：焦点不会跑到后面去。它在 `logic/Root` 里只有一份，内容由打开它的部件给出。

**网络图片（FR-89）**

取舍见 [ADR-0032](adr/0032-pictures-from-the-internet.md)。

- 默认不获取，只显示图片的名称和“未加载”。设置的“通用”里和引导的最后一页各有同一个开关，打开后马上生效，不用重新打开文件。
- 只用于 md 文件、Wiki 和 GitHub 首页的 README。显示文字的部件要主动传入 `useOnlinePictures` 才会获取，所以新的地方默认是不获取。
- 由服务获取：`domain/picture.rs` 判断地址和内容，`engine/pictures.rs` 负责连接。每次跳转都重新检查，只连接检查过的地址。获取不到的显示名称和“没有加载成功”。
- 页面同时最多要 3 张。浏览器和服务之间只有 6 条连接，网站迟迟不回答时不能全被占住。

**图和公式（FR-128）**：Markdown 里的 Mermaid 图和公式直接显示，见 5.92。

**交给系统播放器（FR-84）**

- 浏览器放不了、只有声音没有画面，或者文件太大时，写明原因，并给出“用系统播放器打开”。
- 只适用于文件夹里现有的文件。历史版本和压缩包里的文件不在硬盘上，不为此另存一份。
- 打开文件也可能是运行它，所以只放行 `domain/media.rs` 里的声音和影片后缀；路径不能离开项目，也不能是符号链接，否则一个叫 `song.mp3` 的链接可以指向程序。后缀和界面认识的格式由测试比对。

### 5.14 看板（FR-29 到 FR-31、FR-197）

取舍见 ADR-0011。卡片、任务、对话、工位共用看板入口，任务子页见 [5.138](#5138-任务并进看板fr-197)。

```
 ~/.claude、~/.codex、桌面版的归档 ──只读──▶ engine/talks ──▶ domain/board/trash ──▶ find ──▶ merge ──▶ boards/<项目>.json、.more.json、.beyond.json
                                                                  ▲        ▲
                                                   提交记录 ──────┘        └── 模型（可选）
```

“只读”有一个例外：用户在垃圾桶里确认的删除，见 5.56。

**哪些对话算这个项目的**：在项目文件夹、它的其他 worktree 或里面的文件夹开始的对话；里面的另一个项目除外。一个产品的几个仓库常放在同一个文件夹，而对话开在上一级，所以上级文件夹的对话可以勾选加入。项目自己没有对话、且上级文件夹里不超过 4 个仓库时，默认加入。

**对话变成一张卡片**：一个对话的几个文件先合成一个（5.122），同名的再合并；从同一个开头分出去、又同名的两个，各有一张。所在栏按顺序判断，第一条符合的生效：

| 顺序 | 情况 | 栏 |
| --- | --- | --- |
| 1 | 标题有 `[done]`、`[WIP]`、`[paused]`、`[review]`、`[archived]`、`[deprecated]` 等标记 | 标记说的那一栏，见 5.54 |
| 2 | 最后的提问已回答，任务清单全部完成（最后一步随回答结束，见 5.93） | 完成 |
| 3 | 还有事没完，已经超过 3 天没有动静 | 计划 |
| 4 | 其他 | 进行中 |

**标记的写法**（`title.rs`）：`[状态-类型-范围] 标题`，状态词只有英文，免得每种语言各写一套。按 `-`、`/`、`,` 等分段，第一个状态词决定栏目，其余是标签，最多四个；前面的感叹号表示重要程度，见 5.55。含有表示放弃的词时一律算放弃，如 `[done-deprecated]`；其次是归档，如 `[done-archived]`。没有状态词的 `[backend]` 也是标记，按上表其余各条放。方括号后面紧跟 `(` 的是链接，不算；显示标题和步骤时也只去掉链接的方括号（`plain.rs`）。计划文件里卡片的编号仍按去掉全部左括号的文字计算（`unbracketed`），不能改，见 5.107。在看板上自己写卡片时同样有效。

**AI 回答里的标记**：以 `[todo]`、`[next]`、`[idea]` 开头的行不需要标题，直接列出。`[WIP]` 这类不算，因为那通常是在提另一个对话的标题（用真实对话核对时发现）。

**标题和说明**见 5.57。

**没做完的事变成“想法”**，来源有三种：AI 回答里标题为“还没做”“下一步”一类的列表；AI 提议过但没有开始的任务；用户说“以后再做”的句子。之后出现下面任何一种，就算已经处理，不再列出：用户引用了它；下一句就同意了；后来的提问、完成的步骤、对话标题或提交说明和它相似。

**计划文件**（FR-66，取舍见 ADR-0021）：`shelf.rs` 按名称和位置找文件，`paper.rs` 读内容，`workspace/papers.rs` 负责读写。

| 文件 | 默认读取 | 卡片 |
| --- | --- | --- |
| 根目录或 `docs/` 里的 `TODO`、`BACKLOG`、`TASKS` | 是 | 每个方框一张；里层的方框是它的步骤；超过 150 个时按计划处理 |
| 根目录或 `docs/` 里的 `PLAN`、`ROADMAP` | 是 | 每个文件一张，带进度 |
| 任何 `plans/` 文件夹里的、其他位置的同名文件 | 否，要勾选 | 同上 |

- 扩展名是 `.md`、`.markdown` 或 `.txt`，最大 512 KB，最多读 60 个。`PLAN.zh-CN.md` 这样的译本在有原文时不重复读。
- 没勾的看方框后面的标记，没有标记就放“计划”。勾了的放“完成”：打勾等于 `[done]`，所以 `- [x] [WIP]` 是做完了；只有 `[archived]` 和 `[deprecated]` 这两类比它强，和标题里的 `[done-archived]` 一样，分别放“归档”和“不做了”（`Title::ticked`）。第一次读到时就已经勾上的合成一张，见 5.54。计划勾了一部分时放“进行中”。没有方框的计划 `unsorted` 为真，显示在各栏上方的“待分类”，移动一次后就按用户放的位置。来自文件的卡片都能放回“待分类”，合成的那张除外（`PUT …/cards/{card}` 的 `unsorted`），项目里的文件不变；再次读取后仍在那里，直到用户移走，或文件里的进度变了。只要有这样的卡片，“待分类”就一直显示，空着时是一条窄的虚线框；用手指操作时没有拖动，空的就不显示，改用菜单或卡片详情。别的卡片放不进“待分类”，自己新建的也一样，拖过去时说明原因，见 5.54。
- 把文件卡移到“完成”时，确认按钮写明是否同时勾选文件，默认勾选。只移卡片后，点来源处的“文件未勾选”能补勾。勾选（`PUT …/lines/tick`）带上用户看到的那一行，确定还是它才走 `edit_lines`；说不准就返回 `file_changed`，见 5.107。
- 没有决定是否读取对话时，文件照样读，对话的卡片保持原样。

**相似度**（`likeness.rs`）：中文按相邻两个字、其他语言按单词比较，项目里到处出现的词分量小，少见的词分量大。0.62 以上算后来已经处理过，两条遗留达到 0.8 合成一条；卡片上的“可能重复”从 0.6 起，输入时的提示从 0.45 起。这些数值是用 2026-12-24 本机 7 个项目的真实对话调出来的。

**哪些算用户说的话**（`talks/words.rs`）：去掉程序插进来的内容，例如系统提示、命令、技能的正文和“请求被中断”。对话太长时，Claude Code 会自己写一份摘要接着做，记录里用 `isCompactSummary` 标明；它不算用户的话，不从中找“以后再做”的事，也不当作标题和原话。摘要出现在中间时忽略，后面的回答仍算在上一个提问里；出现在开头时保留，因为卡片的编号由第一条算出，换了编号，用户改过的卡片就会重复。Codex 的摘要另外存放，本来就不读。

**合并**：没动过的卡片跟着对话走，没有依据时消失。用户改过的卡片保持不变，除非对话的状态后来变了，或者这件事后来做了。文件里的一行换了标记，先认出是哪张卡片再合并，见 5.107。

**模型归纳**：发送每个对话的标题、提问、没做完的步骤和最后回答的结尾，以及规则找到的卡片，共约 60,000 字以内，新的优先，放不下的数量会显示。经过和 5.5 相同的许可与遮盖。模型的卡片盖住它所代表的卡片，撤销后原来的重新出现；标题里的标记仍然优先。它同时建议先做哪些，见 5.55。

对话记录可能有几百 MB，大部分是工具的输出，读取时跳过。每个文件只在变化后重读，结果只留在内存里。Codex 的标题不在对话文件里，而在旁边的 `session_index.jsonl`，改名时对话文件不变，所以标题每次都重新读（`codex::named`）。实测（发布版，电脑同时在跑其他任务）：第一次 0.3 到 1.2 秒，之后 0.1 到 0.4 秒。

### 5.15 文件（FR-33）

选型见 ADR-0015。

- 列表来自 `git ls-files`：已跟踪的加上没被忽略的，不跟随符号链接，不进入子模块。只含一个文件夹的文件夹合成一行，例如 `src/main/java`。展开了哪些文件夹按项目记在浏览器里。被忽略的文件默认不显示，见 5.50。
- 默认只读。保存就是 5.12 的就地编辑，范围是整个文件，所以换行符、结尾和拒绝覆盖的规则都一样。被拒绝时输入的内容保留，由用户选择以哪一份为准。
- 不是 UTF-8 或含有零字节的文件不当作文本；超过 8 MB 的只提示，不显示。图片、PDF、Office 等沿用 5.13 的预览。
- 小于 1 MB 的文件每 5 秒重新读取一次，编辑期间不影响输入。

### 5.16 Wiki（FR-34）

取舍见 ADR-0014。

- **找文件夹**：叫 `wiki`、或带有 `Home`、`_Sidebar` 的文件夹优先，其次 `docs`，再其次其他含有页面的顶层文件夹；隐藏文件夹不算。用户的选择存进 `projects.json`。都没有时用 `wiki/`，新建第一页时才创建它。
- **找页面**：先按相对路径，再按页面名。空格和连字符等价，不分大小写。指向本仓库 wiki 网址的链接也在这里打开。wiki 里还没有的页面显示为虚线，点击后可以新建。
- **指向 wiki 外面的链接**（`lib/wiki.ts` 的 `findPage`）：

  | 链接指向 | 显示 |
  | --- | --- |
  | 项目里的文件，不论格式 | 点了在“文件”里打开；带 `#标题` 的，Markdown 预览会跳到那个标题 |
  | 项目里没有的文件 | 不能点，旁边写“找不到文件”，不提供新建 |
  | 项目外面，或者一个文件夹 | 不能点 |

  有没有这个文件看 `GET /files` 的列表，所以被 Git 忽略的也算没有。还没查到或文件太多没列全时先当作有，打开时再说明原因。以 `/` 开头的地址先从 wiki 里找，再从项目的根目录找。页面里的图片用同样的规则。GitHub 的 wiki 是单独的仓库，`../` 不会通向项目或别处。
- **不重画**：定时刷新后，只要一页里的链接答案没变，就沿用同一个函数（`steadyLinks`），所以项目里多出别的文件时，正在看的页面和图片不动。
- **提交**：先 `git add` 这个文件夹，再 `git commit --only`，暂存区里的其他改动不受影响。合并或变基进行中时拒绝。
- **GitHub 的 wiki** 克隆在数据文件夹里，沿用项目自己的提交身份和签名设置。同步时先取后推；两边都有新提交就变基，有冲突则中止，两边都不变。
- 页面和 5.13 的 Markdown 用同一个清洗函数，`.html` 也一样。
- **目录**是导航树，不显示 `_Sidebar` 的原文。`lib/wikiContents.ts` 读它的结构：标题和单独一行的粗体是分组，列表是里面的页面，可以有多层；没有链接的文字保留成小字。没有 `_Sidebar`、它是 HTML、或里面没有链接时，按文件夹分组。
- 目录里没有列出的页面，以及侧栏、页脚本身，收在最后的“其他页面”里，默认折叠，所以不会有找不到的页面。
- 折叠状态按项目和 wiki 记在浏览器里。从别处来到一个页面时，它所在的分组会展开；当前页或有改动的页面在折起的分组里时，分组上有一个点。
- 目录和文件树共用按键规则（`lib/treeKeys.ts`）。

### 5.17 GitHub（FR-35 到 FR-38）

取舍见 ADR-0013。

- **找 `gh`**（`github/login.rs`）：先看 `PATH`，再看安装程序放它的位置：Windows 的 `%ProgramFiles%\GitHub CLI` 和 `%LOCALAPPDATA%\Microsoft\WinGet\Links`，macOS 的 Homebrew。正在运行的程序不知道 `PATH` 变了，从程序坞启动的 `PATH` 又很短。
- **认出一次性代码**（`find_code`）：只看代码自己的样子（`XXXX-XXXX`，大写字母和数字），不看前后的话，因为 `gh` 换过说法。认不出来就会关掉 `gh`，那样用户在 GitHub 页面输了代码也配不上。页面显示代码、“复制代码”和“打开 GitHub”，等用户做完自己更新。
- **没有 `gh` 时**（`features/GitHubSetup.tsx`）给出官网、这个系统的安装命令和“再找一次”，程序自己不安装。令牌用经典的：链接里的 `scopes` 会替用户勾好 `repo` 和 `workflow`；`write:gpg_key` 只有要在这里管理签名公钥的人才需要，由用户自己勾。安装命令按服务所在的系统给（`GET /github` 的 `system`），不看浏览器的：页面可能开在另一台电脑上。GitHub 的文档只写了 `scopes`（见“使用容器注册表”一页），没有写经典令牌的 `description`，所以名字由用户自己起。
- **手动添加公钥**（`KeySteps`）：链接直接打开 GitHub 添加 GPG 公钥的表单（`settings/gpg/new`），不经过有 SSH 和 GPG 两栏的那一页；仍然写明是哪一栏，给自己去找的人看。没有登录时再写一句：加好以后仍显示没有登录，因为登录后才查得到账号里有哪些公钥。公钥在打开设置时就取好，点了马上能写进剪贴板；用户先切走的，`toClipboard` 等他们回来再写。
- **退出登录**：登录是 `gh` 保存的，终端里的 `gh`、借用它登录的程序和经过它的 HTTPS 推送也靠它，所以先说明谁会一起退出，同意后才运行 `gh auth logout`（`Gh::logout`）。有几个账号时 `gh` 要知道退哪一个，先问 GitHub 这个令牌是谁的；2.40 之前没有这个选项，就不带。退出只在这台电脑上：GitHub 仍记得给 `gh` 的许可，页面给出收回它的链接。登录被 GitHub 拒绝时也能退。填写的令牌仍用“删除令牌”，两种不互相影响。登录来自环境变量时 `gh` 退不掉，把原因说出来（`github_logout_failed`）。
- `gh` 给出的令牌在内存里保留 60 秒，否则每次刷新列表都要启动一次 `gh`。登录、登出、换令牌时立即失效。
- 令牌只发给接口地址。上传附件前核对地址是 `uploads.github.com`；CI 日志在别处，请求时不带令牌。
- 空闲 4 秒的连接不再使用。服务器会关闭空闲的连接，如果正好在这时发出请求，就不知道对方收到没有，也不能随便重发，于是会显示“无法连接 GitHub”。
- 还在运行时每 8 秒刷新，否则每分钟一次，窗口不可见时停止。接口额度是每小时 5000 次。
- 状态归成七种：排队、等待批准、运行、通过、失败、取消、跳过。`waiting` 和 `action_required` 是等待批准，`queued`、`pending`、`requested` 是排队。颜色见 7.1。
- 新建仓库前先确认没有 `origin`，免得在 GitHub 上留下空仓库。新建成功而推送失败时，两件事分开说明。
- “仅新建”也会把仓库设为 `origin`，只是不推送，之后用普通的“推送”即可。不关联的话，GitHub 页面仍会当它不存在。
- 发布和生成说明之前先确认标签在 GitHub 上，不在就问是否推送；没有签名的标签照样先提醒（5.9）。
- 合并带上用户看到的提交编号。合并后删除分支失败不算合并失败。
- Issue、PR 和发布说明来自任何人，显示前经过 5.13 的清洗，不加载网络图片。

### 5.18 加载被中断（NFR-3）

网络有变化时（连上 Wi-Fi、开关 VPN），Chrome 会中断正在加载的一切，来自本机的也算（`ERR_NETWORK_CHANGED`）。开机自启时正好会碰到。处理分四层，每层只管自己的范围：

| 没到的是 | 怎么恢复 | 还是不行时 |
| --- | --- | --- |
| 页面本身，仅限自己的窗口 | `desktop/src/load.ts` 重试 3 次；页面自己重新加载时也一样 | 弹出原因和“重新加载”“退出”。这时窗口能直接关掉，不会等页面回答 |
| 界面，和启动需要的脚本 | `lib/later.ts` 在原地重试 3 次；再不行，`public/recover.js` 重新加载页面，最多 2 次 | 显示原因和“重新加载” |
| 打开之后才加载的部分：编辑器、终端、各种预览 | `parts/part.tsx` 用 `later` 重试 3 次 | 只在它的位置说明，带“重试”。别处照常能用，输入的文字还在 |
| 后台计算：代码颜色、PDF | 重新启动，交代过的事接着做 | 代码不带颜色；PDF 说明原因 |

- 优先在原地重试，因为重新加载会忘掉链接里带的项目。Chrome 159 实测可行：中断过的 `import()` 可以再来一次，它需要的文件也会重新取。Firefox 和 Safari 没有试过，所以“这部分没有加载出来”的说明里写了重新加载窗口。
- `recover.js` 排在最前面，不依赖其他任何文件，文字和颜色都写在自己里面：它工作时，别的可能都没有。颜色必须是玻璃界面里有的，由 `later.test` 比对。次数记在 `sessionStorage`，启动成功后清零；记不了就不自动重新加载，免得没完没了。
- 部件自己的错误不归这里管，仍然由 `Crash` 显示。
- pdf.js 的后台程序由 `lib/pdf.ts` 启动，不交给库：库只要有一次没加载成，就永久改在窗口里计算，窗口会卡住，也不再重试。

### 5.20 改写和回看（FR-41、FR-42）

取舍见 ADR-0017。

- 摘取、撤销、移回和整理之前都备份。撤销一个合并时，以它所在的分支为准（`--mainline 1`）。
- 从历史选两个提交比较时直接比较两端，可交换方向。
- 整理只提供还没有出现在任何远程分支上的提交，下面还有保留的提交时才能并入。保存时带着用户看到的提交编号，期间有变化就拒绝（`git_history_changed`）。
- “移回”有三种：保留改动、保留并暂存、丢掉改动。最后一种会先备份未提交的改动。
- 操作记录读取 Git 自己的 reflog，所以在别的程序里做的事也在里面。
- 分支和当前分支在同一个提交时，不提供合并和比较，并写明原因。
- 比较时，如果选中的一边没有自己的提交，就列出另一边多出来的提交和文件；数字仍按选择的方向写。

### 5.21 菜单、确认和数据刷新（FR-44、FR-45）

- 菜单的内容由 `logic/menus.ts`、`logic/sidebarMenus.ts`、`logic/cardMenu.ts` 决定，两套界面相同。输入框、终端和播放器保留系统菜单，因为只有它能粘贴。
- 确认框的默认按钮按后果决定：不会丢东西的操作按回车同意，会丢的操作按回车取消。
- 触发 Git 的操作先演练，把结果告诉用户，同意后才执行，做法见 5.52。
- 几个确认框同时出现时排队，一次只问一个，免得后一个顶替正要点的那个。
- 任何地方改动了仓库，都用 `lib/changed.ts` 的 `announce` 通知各个视图重新读取；它等所有视图都读完才返回。GitHub 的账号或仓库变了用 `announceHosting`，归属标记随之更新。

### 5.22 对话（FR-46）

- 只能打开和当前项目有关的对话，不能借接口读取任意文件。工具的输出不显示，图片只有文件名。
- 继续对话使用 Claude Code 公开的命令 `claude --desktop --resume <编号>`，在对话原来的文件夹里启动，因为它按文件夹查找。Codex 没有对应的命令，只提供复制。
- 程序里不能输入，由所有者决定：已有的对话只在原来的程序里继续。从这里新建的任务可以输入（5.39）。

### 5.23 终端（FR-47、FR-189）

取舍见 ADR-0016。

- 终端运行在服务里，重新加载窗口后还在，最近 512 KB 的输出会重新显示。关闭终端或停止服务时结束 shell 及其子程序。
- “设置 → 通用 → 终端”决定新终端用什么，并显示跟随系统时的程序。新建按钮旁可临时选用另一种，只有一种时收起入口。标签显示实际用的 shell，保存的程序卸载后回退到系统并提示。查找和启动见 5.137。
- 用户输入和程序输出都不写日志。接口和其他接口一样要登录令牌，并且只监听本机。
- 终端库要写 `<style>` 和 `style` 属性，页面的安全策略不允许。`features/terminal/styles.ts` 给它一个替身，把样式改写成允许的形式，安全策略没有放宽。

### 5.24 仓库归属（FR-49）

- 一次 GraphQL 查询读完所有 GitHub 上的项目，每 10 分钟一次。
- 所有者是自己的账号，或者是自己管理的组织（`viewerCanAdminister`），算“我的”；只是成员的组织算“我所在组织的”；其余是“外部”。GitHub 不说明角色时不显示，不猜。
- 没有登录时什么都不显示：GitHub 对未登录的请求不区分“私有”和“不存在”。

### 5.25 贡献者（FR-50）

- 从当前分支的历史统计，不含合并提交，遵守仓库的 `.mailmap`。按查看者时区把作者时间归入周一开始的周，缓存同时核对提交和时区。
- 邮箱相同、名字相同或 GitHub 隐私邮箱里的账号相同，算作同一个人。`root`、`user` 这类常见名字不用来判断。
- 所有人的图使用同一个纵轴和同样的时间段，所以可以互相比较。
- “提交”和“贡献者”两个词右边的数字，说的就是下面那个列表：
  - 提交数和列表用同一个范围（`git/past.rs` 的 `ends`）：勾选“所有分支”时是所有分支和标签，否则只是当前分支。搜索不影响它。
  - 贡献者人数直接取自贡献者列表的结果，不另外统计。没有列出的人也算在内。
  - 还没数完、出错或没有提交时不显示数字，不写 0。浅克隆写“≥”，悬停说明原因。
  - 两个数字各用一个请求，列表和 Git 操作都不等它们。结果记到分支移动或浅克隆补全为止，同一个项目的贡献者同时只数一次。
  - 位置不到 20rem 时改用短写法（12.8万、128.4K）。按字号计算，所以放大字号时也会缩短。德语没有“千”的短写法，保持原样。浅克隆不缩短，因为进位之后“至少”就不对了。
  - 10 万个提交的仓库（每个提交改一个文件），在很忙的电脑上实测：提交数约 2 秒，贡献者 15 到 21 秒，列表不受影响；再次打开时约 1 秒。

### 5.26 添加项目和拖进窗口（FR-2、FR-52）

- **每次查找都有回答**（`features/Found.tsx`，两套界面和首次引导共用）：找到几个、几个是新的，或者都已经在列表里，或者 Sublime Merge 的列表是空的，或者列表里有几个但文件夹现在打不开（例如硬盘没插上）。只认最后一次查找，先开始的慢查找不会盖掉它。回答写在窗口里，并滚到眼前。
- **已经在列表里的不算添加成功**：`AddResult` 的 `known` 由仓库的真实位置决定（`workspace/adding.rs`），列表里存的旧路径也一样，所以链接、结尾的斜杠、里面的子文件夹，以及搬走后原处留了链接的都认得出；原来那一项的名称、分组、置顶和路径都不变。一次加几个时按开始前的列表判断：项目和它的工作目录一起加，两个都算新的，和窗口里写的一致。所有入口都经过 `logic/adding.ts`，由它提醒：一个时橙色，带“打开它”；几个时写数量；有新的才用绿色。首次引导开着时没有“打开它”，因为会开在引导后面。直接打开一个文件夹的按钮（工作目录、有冲突的 wiki）用 `addToOpen`，不提醒。命令 `owo-git-agent <文件夹>` 本来就是要打开它，不提醒。
- 填的文件夹里没有仓库、它自己在某个仓库里时，找到的是那个仓库，和拖进来时一样。外层仓库忽略了它的不算。
- **选择文件夹**（`features/FolderField.tsx`）：所有要填文件夹的地方都用它。按钮只在自己的窗口里有，由外壳打开系统的选择窗口，页面只得到选中的路径（5.29）。浏览器不把路径告诉页面，所以没有按钮。新的工作目录还不存在，选中的是放它的地方（`lib/folders.ts`）。

浏览器不提供拖入内容的完整路径，只给名称、子项、文件大小和修改时间（Chrome 159 上实测）。界面把这些交给服务，服务在已有项目的旁边、它们的上一级和用户的个人文件夹里逐层查找，最多 4 秒。文件的大小和时间都要一致，所以同一个项目的两份克隆也能分清。找到多个时让用户选，找不到时让用户填写，不猜。

拖入的文件夹不是仓库、但里面有仓库时，列出来问是否全部添加。

### 5.27 读取对话的许可（FR-55）

设置里的 `read_claude`、`read_codex` 各有三种状态：没决定、允许、不允许。没决定等于不允许：只数文件个数，不打开任何一个。

- **一次询问，对所有项目生效。** 问题是全局窗口（`Tool` 的 `consent`），不属于某个项目。第一次打开看板时自动弹出一次；直接关掉不算允许，看板上留一个按钮。首次引导开着时不弹。
- **决定之后才有分类。** 没决定时看板只显示说明，并写明原来有几张卡片。允许后先读完，再显示各栏，同时提示读了几个对话、有几张卡片。
- 不允许时，看板照样可以记自己的待办。需要许可的操作（“读取对话”、从卡片打开对话）会再次询问，不报错。
- 答案存好之后才通知看板读取（`announceTalks`），否则服务还不知道新的答案。
- 撤回许可后，下一次读取会去掉来自那些对话、用户又没改过的卡片；从中数出来的用量马上删掉（5.118）。

用法说明里的标记（`lib/boardMarks.ts`）是 `domain/board/title.rs` 的一部分，由测试核对，不会教用户写程序不认识的词。

### 5.28 和模型的对话（FR-53）

- 未发送的问题按项目和对话分开保留，新对话单独一份。输入框上标明接着哪个对话，查看历史列表时不显示输入框。
- 每个对话一个文件，放在数据文件夹的 `chats/<项目 id>/`，不进仓库。有回答之后才保存，所以失败的提问不会留下空对话。
- 发给模型的是最近约 6 万个字符，更早的消息保留在文件里。
- 回答用 `lib/markdown.ts` 处理，规则和预览仓库里的文件相同，不运行脚本。网络图片永远不加载，打开了 5.13 里的开关也一样：模型可以把读到的内容写进图片地址。

### 5.29 窗口（FR-63、FR-64、FR-201）

取舍见 ADR-0020。

- **谁启动谁**：`owo-git-agent open` 找到或启动服务，取得登录链接，再启动 `desktop/` 里的外壳。外壳 2.5 秒内以非零状态退出，就说明这台电脑上用不了，改用浏览器（`app/src/desktop.rs`、`app/src/window.rs`），优先开独立应用窗口，再退到默认浏览器标签页。`open --browser` 直接开浏览器标签页。外壳被系统直接启动时没有链接，它反过来调用 `owo-git-agent open`。
- **Windows 的黑窗口**：主程序要在终端里用，所以是命令行程序，从快捷方式启动它，Windows 就会给它开一个命令行窗口；快捷方式里的“最小化”只能让它缩到任务栏，Windows 11 默认的 Windows Terminal 还不一定照做。所以旁边另放一个很小的 `owo-git-agent-start.exe`（`app/src/bin`），它不是命令行程序，只负责不带窗口地启动主程序；开始菜单和开机启动的快捷方式都指向它。没有它时快捷方式仍然指向主程序。不用 `conhost --headless`，杀毒软件会盯着它。`scripts/windows/no-consoles.ps1` 在 CI 里从快捷方式启动装好的程序，记下出现过的每个窗口。
- **固定到任务栏和 Dock**：系统记住的是窗口自己的文件（`owo-git-agent-window`），点它时不带任何参数。窗口发现没有链接，就按固定的相对位置找到装好的程序（`desktop/src/rules.ts` 的 `programsNear`，和 `app/desktop.rs` 的 `FOLDER` 对应，改一处要改两处），用 `open` 启动它，自己马上退出，不占住安装文件夹。这样启动时“当前文件夹”就是 `window`，而 Windows 不能移动有进程待在里面的文件夹，所以服务和窗口都改在用户的主文件夹里运行（`launch.rs` 的 `detach`）。图标在打包时写进窗口文件（`desktop/scripts/pack.mjs`），否则任务栏和 Dock 显示 Electron 的标志。Windows 上另外用 `setAppDetails` 告诉任务栏固定时应该记启动程序。
- **程序文件的图标**：Windows 从文件里取图标。两个 Rust 程序由 `crates/app/build.rs` 直接写一个资源文件交给链接器，格式很小，不值得为它加一个库；窗口文件由打包脚本写入。`no-consoles.ps1` 比对三个文件的图标。
- **卸载和重装时窗口还开着**：Windows 不能删除正在使用的文件。先给整个 `window` 文件夹改名，改不动就停下并提示关掉窗口，这时一个文件都没少；改名成功后才删。
- **Windows 上第一次打开**：病毒扫描会在新程序第一次运行之前把它从头读一遍，在慢的电脑上点开后将近一分钟没有动静（2026-12-25 在 Windows 11 虚拟机里量到 50 秒）。所以安装的最后把启动程序、主程序和窗口各跑一次（`install/first_run.rs`），在大家本来就会等的时候等完，最多 2 分钟；没跑成不算安装失败。窗口用 `--leave` 和一个临时的数据文件夹，不会关掉正开着的窗口。找正在运行的服务最多等 0.5 秒（`client.rs`），因为 Windows 连没人监听的端口会重试 2 秒。
- **打不开时要说出来**：从菜单打开，没有人看得到命令行里印的字。Windows 上由小启动器弹出系统的消息框，经过 PowerShell，因为直接调用系统函数要写 `unsafe` 代码；Linux 和 macOS 上由主程序发系统通知（`engine/speak.rs`）。消息用系统的语言写，有中文、英文和德文，其他语言用英文；命令行里照旧是英文。命令行印出来的英文就是源头，`domain/opening.rs` 的 `told` 按错误码换成译文，自己写的说明也一起换，系统和别的程序的原话不动。系统的语言（`engine/language.rs`）在 Linux 依次看 `LC_ALL`、`LC_MESSAGES`、`LANG`；`LANGUAGE` 是一串愿望，排在它们前面，取其中第一种有译文的，但按惯例，语言环境是 `C` 或 `POSIX` 时不算。在 macOS 再问 `AppleLanguages`，因为访达启动的程序没有这几个变量；Windows 上启动器把三种译文都交给 PowerShell，由它按 `$PSUICulture` 选，不用多启动一个程序。开机启动时不打扰，只写日志。启动服务之前先查 Git，否则服务自己退出，只剩一句“没有及时启动”。Git 低于 2.45 只在 Windows 上拦下：macOS 从菜单启动时找到的是苹果自带的旧版，不一定是用户装的那个。
- **外壳里没有业务**：看到的一切都是服务的网页。页面只能使用 `desktop/src/bridge.ts` 声明的操作，包括设置标题栏颜色和托盘菜单、显示窗口、处理关闭和退出、接收托盘等入口的请求、打开系统文件夹选择器。加操作时同步 `desktop/src/preload.ts`、`web/src/lib/desktop.ts` 和 `desktop/tests/bridge.test.ts`。
- **Windows 启动器的提示**：找不到旁边的主程序时，请用户解压整个文件夹或下载安装程序。找不到 Git 时给“是／否”，默认选“否”，点“是”才打开固定的 Git 下载页。双击安装和系统卸载也经过这个启动器（5.147）。
- **选择文件夹**：由外壳打开系统的窗口，从输入框里的文件夹或它上面最近的一个开始（`rules.ts` 的 `startFolder`）。页面只得到用户选中的路径，不知道别的文件夹在不在。同时只开一个；开着时页面重新加载过，再点一次得到的就是这一个的答案。断开的网络盘可能很久才回答，所以最多等 1 秒，等不到就由系统决定从哪里开始。网络上的路径（`\\` 开头）不去看，否则 Windows 会拿用户的身份去登录那台电脑。
- **安全**：沙盒和上下文隔离都打开，页面没有 Node。只显示本机服务的地址，其他链接交给系统，并且只限 `https`、`http` 和 `mailto`。发送登录链接之前先确认端口上是本程序。权限只给通知、剪贴板和全屏。窗口只能连接 `127.0.0.1`（`host-resolver-rules`），拼写检查也关掉，否则 Chromium 第一次启动会自己从 Google 下载词典。打包时关掉“当作 Node 运行”等开关。
- **标题栏**：高 36px，由页面画（`parts/WindowBar`，两套界面各有样式）；上面的按钮由系统画，所以弹窗盖住页面时照样能用，样式和左右位置也跟随系统。页面的内容都在 `#root` 里，从标题栏下面开始；弹窗、菜单和悬浮卡片在最上层，自己避开标题栏：页面的高度一律用 `--page-height`（已经减去标题栏），不用 `100dvh`；用脚本算位置时从 `lib/windows.ts` 的 `pageTop` 开始。
- **构建号**：两次构建可以是同一个版本，所以另有构建号，例如 `202612251708-6f8c721c`：构建的时间（当地时间）和提交，末尾的 `+` 表示有没提交的改动。它只在构建页面时产生一次（`web/vite.config.ts`），写进页面，也写进 `build.txt`；程序读自己内嵌的那一份（`app/assets.rs`），所以两边总是一致。标题栏只写时间；“关于”、“通用”、`--version`、`/health` 和日志写全。比较新旧版本只看版本号，不看构建号。
- **社区版**（FR-165）：从 GitHub 下载的都是社区版，许可是 AGPL-3.0 加附加条款（ADR-0081）。
  - 名称处处带 `(Community)`：标题栏、任务栏、系统菜单、托盘、系统通知、“关于”和发布的标题。安装的文件夹和 Electron 的 `productName` 不带，否则更新找不到旧程序。macOS 的 `.app` 带着，因为访达和聚焦搜索显示的就是文件名，而 macOS 上本来就不自己更新。不带它的旧快捷方式和旧 `.app` 在安装时换掉；Windows 任务管理器里关掉的开机启动照旧是关的。
  - 每次打开时先出现一个窗口，写明免费、开源，改过再分发要公开源代码并保留出处，和取得商业授权的联系方式。按一下“知道了”才继续，焦点就在这个按钮上。算一次打开的是新的窗口或标签页；重新加载页面、从托盘里再显示出来不算（记在 `sessionStorage`）。它排在引导和更新说明之前，选图标的询问在它们都关掉以后才出现（`Opening` 的 `children`）。已经有窗口开着时它先等（`useFreePage`）：刚打开就点关闭，先问的是“关闭窗口”，提示不能盖在上面。
  - 更新说明的窗口里，没听说过新引导的人会多看到一个入口（5.121）。
- **代号**：给人看的名字，1.0.0 叫 `Big Bang`（ADR-0061）。写在 `domain/release.rs` 的 `CODE_NAME` 和 `web/package.json` 的 `codename`，由 `check_versions.py` 比对。“关于”、`--version`、日志和发布的标题写它，标题栏不写。
- **发布的构建号**：正式发布在几台电脑上编译，号码由 `release.yml` 产生一次、用 `OWO_BUILD` 传给每一台，时间是 UTC；草稿的标题也写着它。
- **Wayland**：窗口不知道自己的位置，也不知道自己被最小化了。所以只记住大小；要显示窗口时，没有焦点就先隐藏再显示。
- **任务栏图标**：`desktopName` 和菜单条目的文件名相同，桌面据此对应。菜单条目里的 `StartupWMClass` 仍然是浏览器窗口的标识，两种窗口都能认出来。
- **托盘右键菜单**（FR-201）：页面按“等你回答”“正在工作”“额度”排列，空组省略。前两组按等待或工作时间从长到短，分别最多 5 和 8 个工位。点“还有几个”去当前活跃工位最多的项目。下方保留显示窗口、全部获取和退出，原来的项目数和更新提示仍在图标上。
  - 用小灯已有的 `GET /agents/lamps`，`also` 带回被同项目其他人遮住的工位，仍由工位的状态决定（5.129）。不显示刚结束还亮着的灯。问题最多取首句的 40 个字，不记日志。额度按订阅和模型组列出，余量、提醒和预测取自 `Plans` 和 `domain/pace`。
  - 不增加轮询。桌面窗口隐藏时，小灯原来的刷新放慢到每分钟一次，订阅读数每 30 秒用 `GET /plans?refresh=false&cached=true` 读取本机已有的结果。浏览器隐藏时暂停页面轮询，服务后台的额度检查见 5.141。菜单不写时长，文字和编号不变就不重建。Linux 收到菜单打开的事件时，等关上才重新设置。
  - 页面只交给外壳每行的文字和编号，标题的编号为 `null`。动态条目最多 32 行，外壳把显示文字截到最多 200 个 UTF-16 码元。点击时先恢复窗口，再把编号还给页面，过期的编号无效。页面沿用点击弹窗外侧的保护，不能关闭或有未保存的内容时留在原处。等回答的打开对应工位卡片，工作中的打开项目工位，额度打开设置里的用量。
- **关闭窗口**：第一次询问，选择保存在 `keep_in_tray`。留在托盘时窗口只是隐藏，页面继续工作，所以能发现新提交。
- **退出就全部退出**（`desktop/src/main.ts` 的 `leaveAll`、`logic/leaving.ts`）：窗口、托盘图标和后台服务一起停，三个系统都一样；关闭窗口时选“退出”、托盘菜单和 macOS 菜单里的退出都走这里。只有页面登录了服务，也只有它会说用户的语言，所以由外壳请页面来做：先问 `GET /unfinished` 和还在等回答的 Git 命令，有会中断的就列出来，同意后才 `POST /quit`，再关窗口。服务 3 秒内不回答就当作没有，不拦着人退出。页面 3 秒内没有回应（`heard`），或者卡死、崩溃时，外壳只关掉自己，服务留着。更新和安装时关窗口用 `quit`，不经过这里，因为它们自己管服务。
- **系统通知**只在窗口没有焦点时发：新提交（和上次看到的比较，第一次不算）、当前项目 CI 的运行从未结束变成失败、以及界面里弹出的每条提示。推送过的密钥例外，有焦点时也发（5.53）。
- **Ubuntu 的限制**：不在 AppArmor 规则里的程序不能建沙盒，外壳会拒绝运行。安装时写好规则文件，由用户用 `sudo` 放到 `/etc/apparmor.d/`。不使用 `--no-sandbox`，因为窗口里会显示陌生人仓库的内容。这条规则指向用户自己能写的文件，所以能改这个文件的程序也能借用它；从 `/usr/lib` 安装的软件包没有这个问题，留到有安装包时再做。

浏览器窗口作为退路：Chrome 在 Wayland 上忽略 `--class`，自己用地址和路径拼出标识（Chrome 159 上实测），所以打开专用路径 `/owo-git-agent`，菜单条目的 `StartupWMClass` 写同一个标识。标题栏用 Chrome 自己的样式，只改这个程序专用的窗口配置。

标志属于 OwO! 系列：深色圆角底、猫头鹰、肚子上是产品的象征物。这里是珊瑚红，肚子上是分支图，站在树枝上。原图是 `web/public/icon.svg`，改动后要重新生成 `crates/app/assets` 里的两张 PNG。

### 5.30 代码的颜色（FR-51）

- 文件历史与逐行作者共用选中的提交，标题显示短编号，当前一组的说明和作者在滚动时固定在顶端。
- 逐行作者的表格（`features/tools/FileStory.tsx`）里，提交那一列固定 16rem，不随代码变窄；说明和作者各占一行，放不下的滚动显示。一块有很多行时，每个行号单独一行，和代码对齐（`advanced.spec` 用 120 行的文件量）。
- 所有显示代码的地方都用 `features/code.tsx`。命令用其中的 `Command`（`lib/commandColours.ts`），不用高亮库：库只认识 shell 自己的词，`git`、`npm` 都是一片灰。它把程序名和子命令、选项、引号里的文字、变量、把命令连起来的符号分成几种颜色，沿用代码的四种，bash 和 PowerShell 都读得懂；只为了好看，不参与任何判断，所以读错了也只是颜色不对。各段连起来一定等于原文，单元测试用几千行随机的内容检查。回答和 README 里标明是 `bash`、`sh` 的代码块也用它；`.sh` 文件照旧用高亮库。文件树里打开的文件用代码编辑器，它自己上色（ADR-0015）。
- 高亮库只给出文字和种类，由界面拼成元素，从不产生 HTML。Markdown 代码块的语言名只用来查表。
- 差异的新旧两个版本各自上色，再按行分回去，否则一边的注释会影响另一边。
- 代码块没写语言时按明显特征判断（`guessLanguage`），认不出就不上色。库自带的猜测对短代码大多是错的，不用。
- 超过 4 万个字符在后台线程上色，窗口不停顿；差异的行滚动到附近才画颜色。5900 行、56 万字符的差异实测可用。
- 超过 200 万个字符，或有一行超过 5 万个字符时，按纯文本显示并写明原因。这一点当场判断，不等后台，否则提示会晚出现。
- 差异每 4 秒重新读一次。`version` 没变就沿用原来的数据（`useResource` 的 `same`），所以不会重画，也不会重新上色。wiki 的页面列表同理。由 `e2e/checks.ts` 的 `movedMeanwhile` 检查。
- **改动的文件可以有几千个**（例如忘了忽略 `node_modules`）。列表和文件树先画 500 行，再点一次多 500 行（`parts/useFirst.ts`），树里打开的那个文件一定在；数量、“全部暂存”和“全部取消”始终指全部文件。仓库状态没变就不重画。6000 个文件全画出来有八万多个元素，每次点击要卡几秒。

### 5.31 压缩包（FR-57）

取舍见 ADR-0018。

- 两个版本按路径对比，用大小和校验和判断内容是否相同。一边消失、另一边出现的相同内容算“已移动”。旧的文件名放在新名称下面。
- 点开的文件和项目里的文件用同一套预览：图片并排、Office 比内容、Markdown 比段落。文字文件 Git 没有比较过，由 `lib/textDiff.ts` 得出和 Git 相同格式的差异。
- 密码先对所有还没打开的版本各试一次，多数情况下是同一个。只有一个版本打得开时，再单独问另一个。
- 有的 zip 加密后不提供校验和，没有密码就无法知道内容是否变了，界面写“要密码才能比较”，不猜。
- 7z 可以连文件名一起加密，这时没有密码什么都看不到；其他情况先列出文件名。

### 5.32 用量和费用（FR-58、FR-59）

取舍见 ADR-0019。

- 每个到达模型的请求记一行：时间、项目、提供商、模型、功能、token 数、当时的费用。没有任何内容。失败、被截断和中途停止的也记，因为服务商照样收费；连接不上或被拒绝的另外计数，不进次数和费用，见 5.71。
- 写记录的是 `Entry` 的 `Drop`，相当于 Go 的 `defer`，所以关掉窗口时也不会漏。写不进去只记日志，不影响回答。
- 金额是整数，单位是十亿分之一美元。每百万 token 2 美元就是每个 token 2000。相加不会有误差。
- 三种接口对“输入”的定义不同，先统一再保存：Claude 的 `input_tokens` 不含缓存，OpenAI 和 DeepSeek 的包含缓存。
- `domain/prices.rs` 只收录在官方页面核对过的型号，查不到就是“未知”，绝不当作 0。只有请求发给官方地址时才用官方价格，因为中转服务的价格不一样。自己填的价格优先。
- 查看时用后来填写的价格补算当时未知的费用；已经算出的不重算，因为那是当时的价格。
- Chat Completions 要带 `stream_options.include_usage` 才返回用量。有的服务不认识这个字段，返回 400 时去掉它再发一次。
- 模型的选择只影响“问 AI”，存在项目里。所选模型同样受项目的 AI 许可约束：只允许本机时，云端模型不能选，服务也会拒绝。
- **服务器在本机，不等于模型在本机。** Ollama 把名称以 `:cloud` 或 `-cloud` 结尾的模型转给它自己的服务器（2026-12-25 核对 docs.ollama.com/cloud），所以按云端对待：要先同意，“只允许本地模型”的项目不能用，费用是未知。规则在 `domain/model.rs` 的 `is_passed_on`，界面用同样的规则（`lib/usage.ts`）标出来。这种模型可以复制成别的名字，所以提问前还查一次 Ollama 的 `/api/tags`，有 `remote_host` 的也算云端（`Connection::stays_here`）。
- **发给本机和局域网的请求不走代理**（`ai/http.rs` 的 `directly_if_local`），模型和 MCP 服务器都一样：代理会看到本该留在本地的内容，也常常连不上本机。
- 对话里每条回答保存 `source`（模型、用量、费用），但不发给模型。
- 在别处进行的对话不在这份记录里，另外计数，见 5.118。

**用量日历（FR-70）**

- 最上面选用量来源，时间范围、起止日和合计在一起。日历固定显示过去一年（53 周），从周一开始，一周一列，框出合计日期。选一天看明细，范围外的日子注明不计入合计。重新选时间范围回到合计。
- 颜色按名次分四档，不按金额的比例：有一天特别贵时，其他日子仍然分得出多少。免费的日子算最浅一档，费用未知的日子用虚线格。图边切换费用和 token，图例写明单位。
- 上方可以换成智能体的用量，默认按 token 显示。有用 API 密钥付费的记录时，也能换成费用，见 5.71。智能体没有额度那一栏。
- 颜色只有一种，两套界面、深浅色各定一个终点（`--p-heat-high`），中间的由 CSS 混合；相邻两档的距离（OKLab）不小于 11。准确的数字在提示和明细里。
- 整张日历是一个可以聚焦的控件：方向键移动，回车查看。格子很小，所以明细里另有“前一天”“后一天”。放不下一年时格子变大，在自己的区域里左右滚动，先显示最近几周。
- 额度的变化来自 `credit/<年-月>.jsonl`：每次查到余额就记一行，没有变化时最多每小时一行。用掉和充值分开加，中途充值不会互相抵消。换了密钥时记一行空的，因为之后可能是另一个账号，两个余额不能相减。只和前一天之内的余额比较，隔了几天才查到的变化不算在一天头上。
- 不能查询余额的服务商，用起始额度减去到那天为止的费用，界面写明是估算。
- 余额的历史单独存一份，没有加进 `quotas.json`：那个文件拒绝不认识的字段，手动装回旧版时会读不了。自动更新退回旧版不受影响，它会把数据一起还原。

### 5.33 太大的文件（FR-60）

- 界面有三种“太大”：新文件的差异超过 2 MB，文件视图超过 8 MB，预览和压缩包里的文件超过 100 MB。都由 `features/files/TooLarge` 显示。
- 大小立刻显示，MD5 另外请求：它要读完整个文件。每次只读 256 KB，不占内存。离开这个文件时取消请求，读取随之停止。
- 提交里的文件从 `git cat-file` 读，压缩包里的边解压边算，上限同样是 2 GB。
- MD5 只用来核对是不是同一个文件，不作安全用途。

### 5.34 额度监控（FR-61）

- 有两种来源。DeepSeek 允许普通密钥查询余额（`GET /user/balance`，目录里的 `balance`）；其他服务商没有这样的接口，用“起始额度减去设定之后本机记录的费用”代替。界面分别写明是查询的还是估算的。
- 起始额度默认是第一次查到的余额。余额变多说明充值了，默认值随之更新；用户自己填的不变。临界值默认是起始额度的五分之一。
- 什么时候查：距上次超过 10 分钟，或之后用过这个服务商。界面每 5 分钟问一次服务，用过 AI 后马上问（`announceUsage`）。
- 查询失败时保留上次的数字并写明原因。从来没查到过就不显示数字：起始额度可能是人民币，费用是美元，不能相减。
- 每个密钥可能是另一个账号，一个账号又可能有几个币种，所以按“密钥 + 币种”各记一份（`deepseek/<密钥>:USD`）。所有保存的密钥都查，不只是正在使用的。
- 换了密钥就忘掉以前查到的余额，自己填的临界值保留；删除密钥时一起删掉。
- 提醒每天每个服务商最多一次，变严重时立即再提醒。它不会自动消失。没有替用户停用 AI。
- 金额是整数，单位是十亿分之一，币种以服务商返回的为准。从来没有充过的币种显示 0，不提醒，除非所有币种都是 0。正在使用的密钥只要有一个币种充足，“问 AI”里就不标出来。

### 5.35 GitHub 的首页（FR-62）

- 默认内容来自 GitHub 的 `/readme`。找到后才查一次同目录的 [Contents 接口](https://docs.github.com/en/rest/repos/contents#get-repository-content)，最多拿到 1,000 项。只列同目录的文件，识别 `README.<语言>.md`、`README_<语言>.md`、`README-<语言>.md`，也认 `.markdown` 和大小写变体。语言、可选的书写系统和地区用 `domain/readme.rs` 的固定代码表核对，`README.dev.md` 和 `README.old.md` 不入选。目录读不到时仍显示默认正文，隐藏切换。
- 每次进入 GitHub 页面都从首页开始。没有 README 时没有这一项，从上次看的部分开始。
- README 栏头保留当前文件名。只有一份时隐藏语言切换，两到五份用分段控件，更多时用下拉。语言按各自的名称显示，默认文件名没有语言时显示“默认”。初次打开依次采用同窗口为该项目记住的文件、和界面语言最接近的文件、GitHub 的默认文件。找不到记住的文件时继续按这个顺序选，切换成功才记住。
- 选择另一份时，服务重新读取清单，只按默认分支读取列出的路径，令牌只发给 GitHub 接口。旧正文一直留到新正文到达，多次切换只接收最后一次的结果，读取失败时保留正在看的正文并提示原因。查找栏和关键词保留，在新正文上重新查找。
- 图片通过服务从默认分支读取，因为私有仓库需要令牌。图片地址是别人写的，所以含有 `..` 的路径一律拒绝，否则会带着令牌访问别的接口。网络图片按 5.13 的开关处理。
- 相对链接以及同仓库同默认分支的 github.com 链接，指向清单里的 README 或默认那份时在这里切换，带标题地址时切换后滚过去。其他仓库文件仍在浏览器里打开，指向本页标题的链接就地滚动。
- 仓库的地址不直接写在页面上。各部分的左边有一个 GitHub 标志，点一下打开仓库；鼠标停在上面或用键盘选中时，弹出归属、名称、公开或私有、说明和地址，地址可以复制。触屏没有悬停，第一次点只弹出详情，从里面再打开。
- 首页分成两块，各有边框（所有者 2026-12-27 提出）：上面是仓库（所有者和名称、介绍），下面是 README，栏头写文件名，正文里只有它自己的内容。公开仓库的 star 和 fork 数量是两个胶囊标签，跟在上面那块的仓库名后面，不放进 README 的标题，来自已经在读的 `/repos` 接口，不多发请求。没有 README 就没有首页，数量只在标志的详情里显示。私有仓库没有。点它们打开仓库首页，不打开 `/stargazers` 和 `/forks`：没登录 GitHub 的人打开加星名单会得到 404（2026-12-27 查证）。
- 详情由 `parts/HoverCard.tsx` 显示：放在浏览器的顶层，不会被窄栏裁掉；鼠标可以移进去；Esc、滚动和点别处都会关闭。只读的短提示仍用 `title`。
- 离开程序的链接只有两种样子（`parts/OutLink.tsx`）：和按钮排在一起时是 GitHub 标志，在文字或列表里是带小箭头的文字。不用浏览器默认的蓝色下划线。

### 5.36 多个密钥（FR-65）

- **密钥环直接用三个系统各自的库**（`store/keyring.rs`）：Linux 是 `zbus-secret-service-keyring-store`，Windows 是 `windows-native-keyring-store`，macOS 是 `apple-native-keyring-store`。`keyring` 只是把它们合在一起，2026-12-27 时它的正式版还带着有漏洞的 Linux 库（RUSTSEC-2026-0724：同一个用户的程序能让本程序读不到密钥环，不会泄露）。旧库存的新库读得到，改和删也互认，在单独的密钥环里两个方向都试过。
- 没有密钥环时，所有密钥在同一个 `keys.json` 里，改一个要读写整份。所以改动排队（`SecretStore::alone`）：以前两处同时写，例如第一次检查历史和保存服务商的密钥，后写的会盖掉先写的。
- 第一个密钥的编号是 `main`，在密钥环里仍叫服务商的名称，所以升级后不用重新填写。之后的叫 `<服务商>/<编号>`。
- 设置里只存别名和正在使用的编号。接口从不返回密钥，也不返回它的一部分，靠别名辨认。
- 保存需要密钥的服务商和切换默认服务商时，引擎都检查密钥。未填写且存储和环境变量里都没有时，界面说明仍在使用哪一家。
- 环境变量里的密钥排在最后，只能选用，不能改名或删除。
- 用量记录里写明用的是哪个密钥的编号，不能查询余额的服务商按它估算。以前的记录算在 `main` 上。
- 没有自动换用另一个密钥：花谁的钱应该由用户决定。
- **“没有”和“读不到”是两种回答**（`SecretStore::get`，2026-12-30）。以前密钥环报任何错都当作没有，于是忙的时候会叫人重新填密钥，标记“不是密钥”用的那把会被换掉，以前的标记全部失效。

  | 密钥环 | 算什么 | 接着做什么 |
  | --- | --- | --- |
  | 给出密钥 | 有 | 用它 |
  | 明确说没有这一条 | 没有 | 再看 `keys.json`，那里也没有才是没有 |
  | 这个系统没有密钥环（服务器上常见） | 没有密钥环 | `keys.json` 就是正式的存放处 |
  | 锁着、被拒绝 | 读不到 | 不重试，否则输密码的窗口会再弹一次 |
  | 不回答，或者连接坏了 | 读不到 | 重新连接，150 毫秒和 450 毫秒后各再问一次 |

  - 读不到的错误码是 `key_unreadable`，界面写“暂时读不到密钥，再试一次”，旁边有按钮。`keys.json` 坏了也是它。
  - 重新连接是因为密钥环自己重启以后不认旧的连接（`NoSession`，2026-12-30 在单独的总线上用真的 gnome-keyring 试出来的）：以前从那时起所有密钥都变成“没有”，直到重启本程序。
  - 只等 0.6 秒：忙一下能等过去，页面也不会停很久。一页要读所有服务商的密钥，所以一次没等到以后，5 秒内其他的只问一遍。
  - **读不到时不拿别的顶替**，哪怕文件或环境变量里有：密钥环里可能是另一把，两把可能是两个账号，用错了是别人付钱，用户也看不出来。GitHub 的令牌读不到时，也不改用 `gh` 的登录。没在使用的那几把读不到，不影响正在用的。
  - **从没存过密钥的照常用**：存密钥一定会在 `providers.json` 留下那家的记录，所以没有记录就当作没有；本机和内网上的 Ollama、LM Studio 也一样，除非给密钥起过名字。网关不算，它常常有密钥，在本机也一样。环境变量里的因此不受影响。
  - 代价：密钥环一直不回答的电脑上，存过密钥的那几家要等它回答才能用。没有密钥环的不受影响。Linux 上怎样算“没有”：没有会话总线、总线已经结束、总线上没有密钥环或者它启动不了（`keyring.rs` 的 `is_missing`，后两种按错误的文字认，因为那个类型在库的库里）。认不出的算不回答。
  - **读不到时不新建、不覆盖、不删除**。密钥环不肯收新的一把时（例如 Windows 放不下很长的），改存文件，但要先确认密钥环里没有留着旧的，否则下次先读到的是旧的；确认不了就恢复原样，返回 `keyring_failed`。移除时密钥环没回答，文件里的也不动。
  - 改密钥之前先读出旧的，读不到就不改：后面出错要靠它恢复，把“读不到”当成“原来没有”就会删掉它。
  - 转发中的任务遇到读不到，这一次请求返回错误，不发出去，任务不停。
  - 密钥环自己的错误文字不进日志、错误和接口：那是别的程序写的，有的错误还带着条目的原文。只写“没有回答”或“被拒绝”。`keys.json` 坏了也只写它在哪，因为解析的错误会引用里面的内容。
  - 测试用 `tests/common/keyring.rs` 的替身，它能只对某一条、只在头几次或只在写的时候不回答。用 `SecretStore::with_keyring` 或 `Workspace::with_keyring` 换上。

### 5.37 更新和开机启动（FR-67、FR-68）

取舍见 ADR-0022。

- **检查**：每天向 GitHub 问一次最新的正式版本，不带账号和任何使用信息；失败后隔一小时再问。结果在 `update.json`。同一个版本只提醒一次，之后设置按钮上留一个点，托盘的提示里也写着。
- **能不能装**：有公钥，压缩包有签名，程序是装好的，并且不是 macOS。缺一样就只给下载页面。
- **下载**：边下边存到 `updates/`，验过签名才解压；大小、文件名和路径都不相信，只接受普通文件、文件夹和包内的链接。
- **等待**：有 Git 操作、AI 回答、智能体的任务或终端命令时先等着，界面写明在等什么，可以取消。自动安装时还要等十分钟没有人看着界面，也没有写了一半的内容：这样的页面在每个请求里带 `x-owo-visible`。
- **替换**：旧程序先把自己复制到 `updates/previous`，由副本接手：等服务停下，关掉窗口，备份设置和数据，运行新程序的 `install`，启动它并核对版本。备份不成就不更新，直接启动原来的服务。30 秒内不对就全部换回来。原来开着窗口的再打开；自动安装的只回到托盘。
- **页面**：服务重启时盖住页面，免得点了没反应。新版本先试一次、再正式启动，所以页面等它连续答应几秒后才重新加载。有没保存的内容时不自动加载，只提醒。
- **自己动手安装**（`app/renew.rs`）：只换文件没有用，正在运行的服务还是旧程序，而且版本号可能一样，谁也看不出来。所以 `install` 先问同一个端口上的服务有没有会被打断的事（`GET /unfinished`），有就写明并停下，`--force` 才继续。如果只有 Git 操作，就等它做完，加了 `--force` 也等。然后关窗口、换文件、让旧服务退出，最后启动新的，把窗口打开。先换文件再停服务，这样换不成时旧服务一直都在。Windows 上正在运行的旧程序会先改名为 `.old`；这个名字可能还被更早留下的程序占着，那就用 `.old2`、`.old3`，等它们结束后再删，下次安装也会再删一遍（`install/aside.rs`）。窗口的文件夹在用时不能改名，所以最先换它，换不成就什么都还没动。用别的设置文件夹的服务、或者不回答的程序不去碰，只说明。更新时调用的 `install` 也走这里，但那时服务已经停了，所以只换文件。
- **卸载**：同样先问、先停，再删文件，免得没有文件的程序继续运行。Windows 移除“已安装的应用”条目、快捷方式和安装文件。主程序和启动器还在运行时都能先移到 `%LOCALAPPDATA%\Temp`，由系统以后清理。设置和数据留在原处。
- **Windows 应用条目**：覆盖安装、自动更新和退回旧版都经过 `install`。版本号随安装的主程序写入，退回也允许降级；安装程序自己的降级询问见 5.147。
- **两个开关**：“自动检查新版本”和“自动更新”，都存在 `Settings::updates` 里：关掉检查是 `never`，只检查是 `ask`，自动更新是 `auto`。打开自动更新也就打开了检查。不能自己更新的程序（macOS，或者没有安装过的）第二个开关按不动，写明要自己下载。
- **更新内容**：按 Markdown 显示，直接展开，放在按钮下面，因为可能很长。变更记录先写中文，最后一节 `### English summary` 是英文；界面是中文时只显示前面的部分，其他语言只显示英文（`lib/changelog.ts`）。改这个标题就要一起改。
- **两个服务交接**：旧服务先关端口，再收尾，收尾时还占着 `service.lock`。新服务拿不到锁时等最多 12 秒（`main.rs` 的 `take_over`），启动它的一方等 15 秒；还拿不到就退出，并写进日志。
- **更新以后**：第一次打开时出现一个窗口，祝贺并列出这一版多了什么，取代原来的一行提示。内容来自随程序分发的 `CHANGELOG.md`，不联网。判断的办法是窗口记着上次的版本号（`lib/lastVersion.ts`），所以自己下载安装的也会出现；第一次安装和装回旧版不出现。关掉窗口才算看过：更新后留在托盘里的窗口没有人看到，下次打开还会出现。
- **没保存的文字**：窗口每 20 秒、并在每个请求里用 `x-owo-unsaved` 告诉服务有没有。90 秒没有消息就不算，因为窗口可能已经关了。
- **不能改的命令**：旧版本会用新版本的 `install --shell`、`serve --port`、`open --wait --in-tray`，它们的意思不能变。
- **开机启动**：运行 `open --in-tray`，只出现托盘，不弹窗口（Windows 上经过 `owo-git-agent-start.exe`，见 5.29）；没有装窗口时只启动服务。用户在系统设置里关掉时，这里也显示为关闭。卸载时一起删除。

### 5.38 占用空间（FR-69）

- **只看不动**：只读文件名和大小，不读内容，也不提供删除。
- **四种**：项目文件、Git 历史、忽略的文件、新文件，由 `git ls-files` 判断。用户真正想知道的是“删了还能不能找回来”，这四种正好回答它。
- **算的是实际占用的空间**，和 `du` 一致：硬链接只算一次（Rust 的 `target` 里有很多），有空洞的文件按实际算，不进入符号链接和挂载在里面的其他磁盘。Windows 不逐个打开文件就查不到实际占用，用文件大小代替。
- **每次打开都重新统计**，两万到四万个文件约 2 秒。最近一次的结果留在内存里，进入文件夹时不用再等；只留一个项目的。关掉窗口时统计随之停止（`Stop`）。
- **同一仓库的其他工作树**单独列出，不算进总数：它们常常比项目本身大得多，而且容易忘。
- **图**：方块的面积就是大小（squarified treemap），小于 0.4% 的合在一起。图只给鼠标用，下面的列表有同样的内容和操作，键盘和读屏软件用列表。
- **颜色**：两种蓝是项目自己的，暖色多数能重新生成，灰色是新文件。三种色弱下任意两种的距离（OKLab）不小于 7.6，对底色不低于 3:1。

### 5.39 交给智能体的任务（FR-71）

取舍见 [ADR-0023](adr/0023-hand-tasks-to-installed-agents.md)。

```
 任务 ─► workspace/tasks ─► agents/codex  ─► codex app-server（JSON-RPC）
                │      └──► agents/claude ─► claude -p（stream-json）
                ▲                                   │ 请求批准、使用工具
                └──────── api/mcp ◄─────────────────┘
```

- 从“看板 → 任务”派发、批准和验收，卡片、Issue 和失败的 CI 可带着文字跳到这里。
- 从卡片派任务时，要求按项目和卡片暂存在窗口内，派出后才清掉那一份。选“计划”会清掉单独文件夹和推送的授权，引擎也拒绝两者。切回其他权限后要重新选。
- **两个程序翻译成同一组事件**（`agents/mod.rs` 的 `Order` 和 `Event`）。其余代码不知道是哪一个。
- **一轮结束，进程就结束。** 接着说时用它自己的对话编号恢复，所以重启服务后也能继续。
- **权限模式每次都明确指定**，不沿用用户的全局默认。对应关系见 ADR-0023。表单按项目记住上次选的智能体、权限和 worktree；“全部放行”和“允许推送”只对一个任务有效，开始以后就回到默认（`logic/tasks.ts` 的 `remembered`）。接着说沿用这个任务的权限。
- **省掉一次提问的条件**：整行正好是一条 Git 命令，之后会有预演来问，并且本轮已经见过 `bin/git` 工作（登录 shell 可能把真的 `git` 排到前面，macOS 会）。只看不改的命令因此也先告诉服务一声，最多等 3 秒：电脑很忙时，招呼来晚了会让第一条命令多问一次，预演不会因此省掉。拆词在 `git_command/shell.rs`，规则和 bash 一样，拿不准就不省；`tests/shell_words.rs` 用随机的行和真的 bash 对照。带 `-c` 等设置的不省。省掉的提问记成欠账（`Live::owe`），所以命令改的是别的仓库时也一定会问。判断和显示都用完整的命令，不截断。
- 智能体的错误输出一直有人读，只留最后 8 KB。没人读的管道写满后，对方会停住不动。
- **批准**：Codex 在自己的连接里问；Claude Code 通过 `approve` 工具问。它默认只等 60 秒，所以在服务器条目里写了一天。过程的报告和批准走两条路，批准会先等对应的报告出现，否则顺序会颠倒。
- **推送默认关闭**，由 Git 拒绝，不看命令怎么写。规则要写远程的完整地址：Git 选最长的匹配，用户自己的规则可能比 `https://` 更长。只用于推送的地址要用 `insteadOf`。智能体故意清掉环境变量仍能绕过。
- **允许推送时也只推这个仓库**，不顺带推子模块和没说到的标签，用环境变量设 `push.recurseSubmodules` 和 `push.followTags`（`Pushing::Alone`），理由见 5.52。
- **连不上模型**时，Claude Code 会无声地重试好几分钟。没有任何回答的第三次就停下并说明。
- **停止**先请它自己停，8 秒后结束进程。程序关闭或重启时任务也停下，过程里写明原因（`task_cut_off`）；还没回答的请求标为 `unanswered`，不写成用户拒绝了。
- **智能体有单独的许可**（`RepoEntry::agent_policy`，两个智能体共用）：它们自己打开文件，5.5 的去掉敏感文件和遮盖对它们不起作用。“问 AI”的许可不算数，派任务和接着说都检查（`may_see`），没问过时返回 `agent_consent_needed`；`AiPolicy::LocalOnly` 时拒绝订阅任务，只可按 5.144 派给符合项目许可的本机来源。询问框有自己的说明（`logic/consent.ts`），新任务的表单里常驻一句，所以以前允许过的人也看得到。
- **它们能读到哪里**（2026-12-25 核对两家的文档）：Codex 的 `read-only` 和 `workspace-write` 默认都能读全部文件，不只是项目文件夹。Claude Code 的自动模式读文件夹以外的文件不问，手动模式的文件工具会问。worktree 里没有被 Git 忽略的文件，但挡不住它们去读别处，所以界面写“也可能”。
- 任务的过程存在 `tasks/<项目 id>/`。失败命令的输出尾段另存，见 5.146。任务后的检查没通过时，保留它输出的最后 4000 个字符，密钥先遮盖。日志里只记用了哪个智能体和权限。
- 任务没能开始时，清理准备好的文件夹、分支和记录（`forget_task`）。独立工作树相对初始快照已有改动时，返回 `file_changed`，保留目录和失败的任务。清理出错也保留任务，可以重试撤回。
- 智能体说的话都标“≈”；最后一段是结果，用浅黄底。中间的话很短也很多，全用浅黄底会盖过要批准的那一条。

### 5.40 验收（FR-72）

- 开始前存一份快照（`git/snapshot.rs`）：所有文件，包括未跟踪的，用临时的索引，不动用户的索引和分支。它做成 `git stash` 的形状，所以能当备份恢复。
- “直接在项目里做”始终用任务所属的主项目。即使从另一个工作目录派发或验收，执行、看差异、采用和撤回也都用主项目的文件夹。
- 改动 = 现在和快照的差别，所以任务开始前就有的改动不会算进去。用户在任务期间自己改的分不出来，界面在撤回前说明。
- **撤回**先备份，再还原文件、索引和分支。新文件移到 `.git/owo-trash/`。分支已经换了就拒绝。独立工作树的撤回可重试。已清掉的工作树、分支和快照引用会跳过。
- **worktree** 放在数据文件夹的 `worktrees/`，从最后一次提交开始。采用时提交并删除文件夹，留下分支，用已有的预演来合并。
- **文件夹里有别的 Git 仓库**（智能体克隆或新建的）时，Git 只记下它停在哪个提交，里面的内容不进分支，也不进备份；还没有提交的仓库，Git 连这一条都记不下，整个暂存都会失败。所以采用和撤回都先查（`git/inner.rs`、`tasks/result.rs` 的 `nothing_unseen`），拿到锁以后再查一次：
  - 采用：停下，请用户先移走，不能跳过。带着一条空的引用进分支，拿到分支的人也打不开它。
  - 撤回：列出来，用户同意后才删。请求里带着看过的那几个，多出来的重新问。
  - 直接在项目里做的任务不删文件夹：采用时原样留着，撤回时整个移到 `.git/owo-trash/`。
  - 被忽略的仓库不算，它们本来就进不了提交，例如下载的依赖；手写的归下面“被忽略的文件”。
  - **子模块另外查**（`git/submodule_loss.rs`）：它的历史存在任务文件夹自己的 `modules/` 里，会一起删掉。没推送的提交、没提交的文件和备份，采用时要先推送或移走；只剩忽略的文件时列出来问一次，因为它们没法推送。撤回时全部列出来，同意后才删。手动删掉任务文件夹后，仍用 `losses_with_record` 查 Git 工作目录记录里留下的子模块历史和备份。同意的是看过的那个状态（`Loss.state`），变了就重新问。见 5.67。
  - **被忽略的文件**（手写的 `.env`、生成的报告）不进提交，也不进备份，所以采用和撤回都先列出来：前 20 个，更多的写数量，同意后才删（`tasks/result.rs` 的 `ignored_in`）。带回的 `IgnoredFiles.state` 由全部名称算出，多了新的就重新问；一个整个被忽略的文件夹只算一项，里面再多出来的不重新问。
  - 能重新生成的不列也不问，只看文件夹自己的名称，名单和查找项目时跳过的是同一份（`domain/ignore.rs` 的 `is_generated`）。拿不准就问：`build/` 里有项目文件时，`build/.env` 照样列出。链接不列，它指向的内容还在原处。
- 原地可写任务在启动和续做前按主项目占位，撤回原地任务时也要占位。已有任务占位、正在写文件或还在运行检查时，返回 `task_running`。同一任务的续做、采用和撤回互斥。

### 5.41 给智能体的工具（FR-73）

取舍见 [ADR-0024](adr/0024-tools-over-mcp.md) 和 [ADR-0042](adr/0042-agents-ask-for-git.md)。

- 外部智能体的 MCP 清单有 15 个工具。13 个只读，覆盖状态、预演、冲突、看板、CI、提交、逐行历史、占用空间、各家订阅额度和对话（`talks`、`talk`）。两个按各自的规则取得许可：`request_git` 每次申请 Git 操作都由用户决定（5.77），`ask_talk` 按互看互问档位和计费方式向对话副本问一句（5.142）。任务的令牌只在它运行时有效，范围限于自己的项目。界面的令牌从不交给智能体，因为它能打开终端。
- 用户自己开的智能体启动 `owo-git-agent mcp`，由它转发到服务，并告诉服务自己是谁、在哪个文件夹（5.74）。它们的设置里没有密钥和端口。Claude Code 和 Codex 由它们自己的命令修改；Antigravity 由本程序直接编辑 `~/.gemini/config/mcp_config.json` 中 `mcpServers.owo-git-agent` 一条（不启动 `agy`，时限 `timeoutSeconds: 1800`）。“设置 → MCP”最上面集中显示本程序自己的服务（`features/mcp/OwnServer.tsx`，FR-180）：已装智能体的连接开关（复用 `ToolsList` 和 `useAgentTools`）、可展开的工具清单以及可复制的 `owo-git-agent mcp` 命令；下面的外部 MCP 服务加单独标题。能接上工具的程序用独立的 `Program`（`domain/programs.rs`：`claude`、`codex`、`antigravity`），不给会落盘的 `domain::board::Agent` 加第三种。
- 项目只允许本地模型时，涉及该项目的工具会被拒绝。`quotas` 和项目无关。
- 外部的智能体在项目的某个工作目录里工作时，看到的是那个目录的分支和文件，不是主文件夹的（`place_around`，认得 5.65 的全部工作目录）。看板、许可和“别再问”按项目算。
- **`board` 工具只给精简结果**（`workspace/tools/board.rs`）：单次回答按 Unicode 字符数不超过 6000，经过 `Masked` 遮盖和 `limit` 截断，藏起来的卡片（`is_covered`）规则不变。不带参数时按“正在做 → 待验收 → 计划 → 想法”排列，栏内沿用用户选的顺序（默认按重要程度降序），每张卡片一行（栏、编号、感叹号重要程度、标签、剩余步骤数和截短的标题），不写空字段，列表里不带说明（note），以便多装卡片、省 token。放不下时末尾写明每一栏还剩几张、下一页的 `offset` 和当前 `numbering`；正在做本身就超过上限时也会按顺序分页，保证单页不超长且每次至少前进一张，翻完所有页一张不少、一张不重。可选参数 `stage`（`doing`、`review`、`planned`、`idea`、`done`、`archived`、`dropped`、`open`）、`offset`、`card`（单张卡片的完整说明和全部未完成步骤，不能与 `stage`/`offset` 同用）、`numbering`（核对编号是否因标记改动而变化，见 5.107）。参数写错或编号对不上时返回报错说明，提示重新读取，不当作没有卡片。“问 AI”共用同一个工具。
- **`codex exec` 提示**（`features/pack/PackTools.tsx`、`logic/agentTools.ts`）：在 Codex 那一行放进折叠项 `Disclose`，说明一次性模式无人确认、Codex 会自己取消 `request_git`，提供可复制的 `-c 'mcp_servers.owo-git-agent.tools.request_git.approval_mode="approve"'` 供用户自行决定，不替用户写进设置；真正的同意仍在本程序里点。

### 5.42 订阅的额度（FR-74）

- 订阅是一段时间里的百分比，会自己恢复，所以和余额（5.34）分开。Codex 来自 `account/rateLimits/read`（它说已经到上限时，即 `rateLimitReachedType` 是 `rate_limit_reached`，用得最多的那一项算用完，不管百分比是不是还差一点）；Claude Code 来自 `/usage` 附带的数据，它还没有用真实的订阅验证过；Antigravity 来自 `agy usage --json`（`agents/antigravity.rs`），不花额度，与连接工具共用 `workspace/programs.rs` 的 `Program`，不给落盘的 `domain::board::Agent` 加取值。
- Antigravity 的额度用 `agy usage --json` 读取。`5h` 为 300 分钟、`weekly` 为 10080 分钟，`scope` 保留英文组名原文，`used` 由剩余比例往多用的方向取整（`ceil`），缺 `reset_time` 照收。看不懂的一格跳过，全都看不懂则报 `agent_failed`。退出码 1 仍报 `agent_failed` 并保留旧额度，同时清除套餐缓存，因为没登录时也会退出 1。通过 `agents::locate("agy", "OWO_GIT_AGENT_ANTIGRAVITY")` 查找（含 `~/.local/bin`），找不到就不出现在列表和 `quotas` 里。
- Antigravity 的套餐在读到额度后用 `agy acp` 在后台查。在数据文件夹下的专用空目录初始化，收到 `tier: true` 才开会话。已有编号就续接，明确拒绝续接才新建。读完关闭会话，结束整组进程，约 20 秒为限。名称去除控制字符和方向字符后合成一行，最多 40 字。界面将 Google AI Pro、Ultra、Plus 对应显示为 Pro、Ultra、Plus，其他名称照显示。套餐名、查询时间和会话编号只落盘在 `plans.more.json`。两种查询的输出都不进日志，也不运行会打印邮箱的 `agy login --status`。
- 查询要启动那两个程序，所以只在打开设置、或在这里用过任务之后才查，最多 10 分钟一次。在终端里换了账号的，点订阅标题旁的刷新按钮。派任务时只用已知的安装和登录状态。
- **Claude 桌面版有自己的登录**，命令行版用不到（2026-12-26 在 Linux 上核对：桌面版登录着，`claude auth status` 仍是未登录；官方文档没有写）。所以只登录了桌面版的人看不到额度，列表里直接写明原因。不去读桌面版保存的登录信息。两边用同一个账号时额度是同一份。
- **是哪种订阅**：Codex 的 `account/read` 给出 `planType`，`lib/plans.ts` 换成人们熟悉的名称，不认识的不显示。Claude Code 没有接。
- 任务的用量记在同一个账本里，`feature` 是 `task`。统计时和 API 分开。用订阅还是 API 密钥付的，见 5.71。
- **不重复算**：Codex 每次更新限额时会把上一次的用量再报一遍，新一轮刚开始时也会，所以只算累计值（`total`）的差。累计值跟着对话走，存在任务的 `counted` 里，下一轮接着用。
- **Claude Code 的累计值从哪里开始，每一轮先问它**（FR-177）。从 2.1.277 起，接着一个对话时，它从“上一个自己正常退出的进程”报出的累计往上加（[官方文档](https://code.claude.com/docs/en/agent-sdk/cost-tracking#accumulate-costs-across-multiple-calls)）。本程序的每一轮用完就结束进程，什么都不留；用户在终端里接着说过再退出，就留下了，之后的每一轮都从那个数开始。所以接着对话时，先用 `get_usage` 问它现在是多少，答了才把用户的话发过去，这一轮只算多出来的。
  - 这个问题不进对话，也不问模型。答案按模型分开，有准确的 token 和估算的金额；`get_session_cost` 的文字是取整过的，不能用。
  - **不知道从哪里开始，就不写数字。** 拒绝、10 秒没有回答、回答里缺了数字时，这一轮报的累计可能含着以前的，所以只记“用过，用量未知”，日志里写一行；同一个进程的下一次从这里往上算。早于 2.1.277 的版本每次都从零算，`init` 里的 `claude_code_version` 说得出是哪一版，它们照常记。
  - **累计变少了，就是重新开始了**（例如 `/clear`）：所有模型的 token 和金额一起从零算，不能只有一样重来。以前有的模型不见了，分不清剩下的含着什么，也记未知。以前的金额不知道，差额也是未知，不当作 0。
  - 模型答过、一轮的结果里却没有数字（失败时会这样），也记一条未知。
  - 不比较“多出来的够不够这一轮用”：结果里的 `usage` 没有子代理用的。
  - `get_usage` 在它的类型说明里标着“以后可能会变”。2026-12-26 用真程序 2.1.358 加本机假模型核对过：在别处用了 5 万再退出，回到任务做两轮、每轮 1 万，两轮都先答 5 万、再报 6 万；没有网络、对话已经不在时也不会停住。
  - 对话中途换编号时，账本和“外面的对话”不会各算一次：2026-12-27 用同一版试过，`/clear` 换了编号，先发带新编号的 `init`，再回答；`/compact` 不换。程序从 `init` 记住每个编号（`Event::Known`）。

### 5.43 预演智能体的 Git 操作（FR-75）

取舍见 [ADR-0025](adr/0025-rehearse-git-of-agents.md)。

```
 智能体 ─► bin/git（本程序，guard.rs）── 只看不改 ──► 真的 git
                    │ 会改动
                    ▼
              /git-wishes ─► 在副本里执行 ─► 前后两幅图 ─► 用户 ─► 备份 ─► 真的 git
```

- 命令分成 18 种（`Operation`），设置里的 `rehearse` 记录总开关和单独关掉的几种。不认识的命令先查别名；以 `!` 开头的别名是一行 shell 命令，直接把它的内容拿去问用户。改设置（`config`）、清理（`gc`）等少见的命令算“其他”，不认识的命令也算。`--help`、`-n`、`--dry-run` 可能是别的选项的值，也可能被后面的词取消，所以整条命令都认识时才算“只看不改”（`trial::is_dry`）。`tests/harmless.rs` 用随机的命令和真的 Git 检查：算作只看不改的什么都不能变，预演允许的不能启动程序。
- **预演发生在用户同意之前，所以只试允许清单上的写法**（`domain/trial.rs`）。Git 启动程序的办法太多：`--upload-pack`、`-x`、`-s <名称>`、没做完的变基里的 `exec`，长选项还能缩写；`--no-dry-run` 会让预演变成真的推送。清单以外的一律不试，改为说明原因并请用户看命令本身。增加选项前，先确认它不启动程序、不写到项目外面、不联系别的地址。
- **路径只能在项目里**（`git/rehearse/paths.rs`、`domain/git_folder.rs`）：智能体和“问 AI”的命令不能用 Git 自己的文件夹里的路径，按系统的方式解析后再判断。这样的命令不预演，也不执行，直接说明原因。`mv` 另外不能经过链接。
- **副本核对过才继续用**（`seal.rs`）：命令执行后，先确认副本的设置没有变，再在里面运行下一条 Git。变了就不给预演图。
- **同意的就是看过的**（`basis.rs`）：显示问题之前记下这条命令所依赖的东西，例如用到的分支、储藏和暂存的内容，执行之前再比一次，密钥也重新查。不一样时，任务里重新预演再问一次，“问 AI”让模型重新看。和命令无关的文件变了不算。
- `git checkout <名称>` 只有项目知道是分支还是文件（`operation_of`）；是文件就算“放弃改动”。
- 获取和推送只联系项目已有的远程。预演获取时关掉 `followRemoteHEAD`，否则 Git 会新建 `origin/HEAD`。预演推送时不运行项目的钩子。`fetch --depth` 之类带着 `--dry-run` 也会截断本地的历史，不在清单上。
- 副本：`objects/info/alternates` 指向原仓库；分支、储藏、没完成的操作和索引照抄；文件从快照写出。原仓库的文件、索引和分支都不变，由 `tests/rehearse.rs` 逐项比对。
- **没改过的文件在副本里也必须是没改过**（所有者 2026-12-27 在 Windows 上遇到）：索引里记着原文件的大小，大小不同，Git 不看内容就当成改过。Windows 上 Git 写出 CRLF，而编辑器或智能体写的是 LF，于是演练拉取报“本地修改会被覆盖”，终端里 `git pull` 却正常。所以副本里的文件照 Git 保存的样子写，不转换换行（`info/attributes`）；大小对不上的条目重写一遍，让 Git 比内容（`copy.rs` 的 `forget_sizes`）。由 `tests/line_ends.rs` 检查。
- 拉取 = 获取的 `--dry-run` 加上在副本里合并或变基。提交会先下载到原仓库，但没有分支指向它们。
- 智能体自己的文件清单（设置了 `GIT_INDEX_FILE` 的暂存）不算用户的操作。用户同意的命令所启动的程序，例如钩子，不再问一次。
- 动画在 `lib/flip.ts` 的 `places` 和 `play`：比较切换前后每个 `data-key` 的位置，再从旧位置移到新位置。它不知道画的是什么。消失的元素用副本淡出，被提交的文件飞进新的提交。
- 决定之后，步骤收成一行，可以展开重看。
- 预演和任务存在一起，任务子页每秒读一次，所以文件名单只存前 200 个，另存总数（`files_total` 等）；界面上的数字用总数。核对“同意之后有没有变”仍看全部文件。
- **被忽略的文件不会被默默盖掉**（`git/spare`）。Git 切换、合并、变基、摘取、撤销、重置、取回储藏时，会直接换掉同名的被忽略文件；`--no-overwrite-ignore` 只对切换和快进有效。它们不在提交里，也不在备份里，所以会丢时就不执行，写明是哪几个（`git_would_replace_ignored`）：
  - 只看“只有这里有”的：被 Git 忽略、不是能重新生成的文件夹、也不是链接（`Git::only_here`）。没有就立刻放行。内容相同也放行。文件和文件夹同名、整个被忽略的文件夹、不分大小写的系统都算在内。
  - 本程序自己的操作在备份之前调用 `Git::spare`，说明会写哪些文件。预演在副本里跑同一个函数，看的是真实文件夹（`Git::stands_for`），所以结果和执行一样。
  - 智能体和“问 AI”的命令看副本：最后写了什么，变基途中经过了哪些提交。关掉预演、“全部放行”时也查（`Git::passes_unseen`）。MCP 申请的命令走同一处（`proposals.rs`）。
  - 子模块切到别的提交、更新到记录的提交之前，在子模块里同样先查。删除工作树和子模块时列出的也是 `only_here` 这一份，能重新生成的不列。
  - `git clean -x`、`-X` 先用 `--dry-run` 问 Git 会删什么，会丢就拒绝（`git_would_delete_ignored`），可以在终端里自己运行。只删能重新生成的，就写进预演。
  - `tests/spare_commands.rs` 拿真的 Git 当裁判：每条命令最后都真的跑一次，文件没留住才应该拒绝。
- **没法预演的命令先问**，关掉预演也一样（`Git::passes_unseen`）。没人说得出它会做什么，所以要有人看一眼：
  - 选项不在清单上，或者命令前面带了会改变结果的东西，例如 `-c`、`--exec-path`、`--icase-pathspecs`（`trial::can_be_tried`）。前面只认说明位置的和不影响结果的几个（`git_command/front.rs`），其他一律算没法预演。
  - 它改的东西预演里看不到（`out_of_sight`）：别的工作目录、子模块的开关、设置，还有 Git 的旧记录（`reflog`）。只有旧记录才找得到的提交不会备份，问题里会写明没有预演。
  - 项目文件太多，或者还没有第一次提交（那时备份也存不下）：只问会改写或删除文件的命令，`add`、`commit` 照常执行。
  - 设置了编辑器（`GIT_EDITOR`）时，只有会打开它的命令算没法预演（`trial::opens_editor`）。清单写的是不会打开的，没写到的都算会。
  - 只添加东西的 `git worktree add` 不问（`trial::only_adds`）。带 `--force`、`-B` 的仍然问。
  - 智能体自己先来问许可时，这样的命令只问一次（`is_asked_later`）。“问 AI”和 MCP 申请本来就每条都问；关掉预演时，也会写明没法预演的原因。
- **命令是关于哪个文件夹的**（`rehearse/about.rs`）：看 Git 的存储位置和文件夹是不是一对，环境变量 `GIT_DIR`、`GIT_WORK_TREE` 写的位置也算。
  - 项目的其他工作目录也算项目：一样预演、检查和备份，问题里用 `-C` 写明在哪个文件夹。
  - 属于这个项目，却对不上任何一个文件夹的，既画不出来也没法备份，所以不执行，并告诉智能体到哪个文件夹里、怎么写。
  - 别的仓库不管。子模块现在也算别的仓库，要不要改列在待办里。
- **不是忽略的文件，备份里也没有的**（`rehearse/apart.rs`、`git/spare`、错误 `git_would_lose_work`）。发现会丢，就写明前几个并拒绝：
  - `git worktree remove`：那个文件夹里没提交的改动和新文件、别的 Git 仓库、子模块里没推送的内容。能重新下载或生成的不算。文件夹已经不在时，看 Git 的记录里还有没有子模块的历史，`prune` 和占用同一位置的 `add` 也一样。
  - `git submodule deinit` 和 `git rm <子模块>`：子模块里没提交的和被忽略的文件，包括子模块里的子模块和别的仓库。它的提交留在项目里，不算丢。
  - 在子模块的位置写别的东西，例如切换到一个那里是普通文件的分支：同样看子模块里有没有这些内容。本程序自己的操作也查。
  - 文件夹里的另一个仓库被整个删掉，或者换成同名的文件。备份只记得它停在哪个提交。
  - 一次丢掉的储藏超过备份上限的一半：它们会把彼此和更早的备份挤出去。
- **同意之后、执行之前再比一次**：`basis` 记下这条命令依赖的内容，还有被忽略的文件、别的仓库和子模块里没提交的文件各有哪些名字，有一样变了就重新预演再问。它不记别的工作目录，所以 `worktree` 和 `submodule` 的检查另外重做一遍（`spares_apart`）。从比较到 Git 真正开始之间仍有极短的空隙。
- **每轮单独验证本机服务**（`tasks/access.rs`、`guard.rs`、`hold/service.rs`）。替身从本轮 `bin` 上一级的私有文件读取端口和专用口令，只连 `127.0.0.1`。先用派生标识问 `GET /agents/holds`，证明正确后才在同一连接把口令和命令交给 `POST /git-wishes`，收到决定还要核对证明。只读命令即使握手失败也照常执行。写操作无法验证服务时一律拒绝，沙盒里操作其他仓库也一样。已获同意的命令启动的钩子和智能体用自己的索引暂存时，省去重复询问，仍要验证服务。
- Git 口令只能问 Git。项目命令的环境里没有 Git 或 MCP 口令。每轮结束时撤销口令，清除等待中的决定和替身的报到记录，删除临时目录。和 5.126 一样，同一系统用户的脚本仍能读写该用户的文件或绕过替身，命令执行只应对可信项目开放。
- **执行前的备份**（`git/keep.rs`）还包括：会从列表里消失的储藏（`stash drop`、`stash clear`、`reflog`、`update-ref`），删掉或顶替工作目录时没有分支的提交，`update-ref --stdin` 的清单里写到的分支。
- `tests/spare_work.rs` 和 `tests/spare_submodules.rs` 同样拿真的 Git 当裁判，`tests/unseen.rs` 检查关掉预演时问不问。以后要补的列在待办里。

### 5.44 “问 AI”的工具（FR-76、FR-77）

取舍见 [ADR-0026](adr/0026-ask-ai-looks-things-up.md)。

```
 问题 ─► chats/answer.rs ─► 模型 ── 要查东西 ─► chats/looks.rs ─────► 结果送回，再问一轮
              ▲                 ├─ 提议 Git ──► 白名单 ─► 预演 ─► 用户 ─► 备份 ─► 执行
              └── 直到有答案 ◄──┴─ MCP 工具 ──► 第一次先问用户 ─► engine/mcp
```

- 三种接口的格式在 `engine/ai` 里翻译，循环只认 `Call` 和 `Outcome`。模型说过的话原样送回，思考内容也在里面。
- DeepSeek 一旦有工具，就要求带上以前每次回答的思考内容。那些没有保存，所以以前的对话并成一段文字发过去。
- 提示词要求从项目根用 `/` 写路径。模型没有写、建、改、删文件的工具，遇到这类要求直接给出文件内容，提示可在“看板 → 任务”里交给智能体，不尝试 Git 命令。
- “问 AI”和 `/mcp` 已开放的同名工具共用 `git/model_path.rs`。没有 `path` 时也认 `file`、`file_path`、`filepath` 和 `filename`。去掉两端空白、成对引号或反引号、开头的 `./`、项目根的绝对路径或单个 `/`。先认原名，再把反斜杠当分隔符。大小写或只写了末几段时，只在 Git 清单中找，多个匹配最多列 5 个让模型选。查看某次提交时用那次提交的清单。
- 读文件只限 Git 跟踪或没有忽略的，最大 4 MB。拒绝 `..`、`.git`、链接和越界路径，认出文件后再查一次敏感路径。搜索用 `git grep`，20 秒为限。
- 只匹配到一个文件时，模型和界面都看到实际读到的完整项目相对路径。候选和 `find_files` 先排除敏感文件。读不到时第一次就提醒换路径或先用 `find_files`，被忽略或可能含密钥的文件直接说明不给读。同一轮回答里相同的读文件参数失败后不重复读取，调用 Git 或 MCP 后重新查。
- 提议的命令由 `domain/proposal.rs` 的白名单检查。程序不允许时告诉模型未询问用户，演练确认目标文件不存在时直接返回 Git 的原因，两种都记为失败。只有用户不同意命令才记为拒绝。执行前再比一次它依赖的东西和密钥（5.43），变了就让模型重新看。
- 执行放在独立任务里：关掉窗口会取消回答，但不会中断 Git。
- 等用户回答时没有时限。停止回答，问题也一起消失。
- 查过什么随回答保存（`Said::used`），不含查到的内容。工具的错误码、最多 5 个候选路径和 MCP 工具的报错文字随 `tool_ended` 发出，另存到 `chats.more/<项目>/<对话>.json`，按消息和工具序号对应，删除对话时一起删（ADR-0059）。MCP 报错先遮盖密钥、用 `revealed` 标出隐藏字符，最多留 300 字，按纯文字显示。
- 回答中和重开对话后，指向或聚焦标签显示一句原因，点击或按回车在行下展开、收起。旧记录、第二个文件读不到或对不上时只显示普通标签。每次工具调用日志只记自带工具名（外部统一为 `mcp`）、结果、错误码和耗时毫秒。
- MCP 服务器在需要时启动，闲置 10 分钟后结束。连不上的写在记录里，不影响回答。来自市场的另有规定，见 5.120。

### 5.45 改写选中的行（FR-78）

- 收到的是编辑器里的文字，可以还没保存。前后各带约两万个字符作参考，令牌先遮盖，回来后还原。
- 差别由 `git diff --no-index` 算出来，所以和别处的差异视图一样。
- 用了之后只进编辑器，保存仍走原来的检查：文件被别处改过就拒绝。

### 5.46 ChatGPT 账号（FR-79）

取舍见 [ADR-0027](adr/0027-sign-in-with-chatgpt.md)。

- **和 OpenAI 分得清**（所有者 2026-12-27 提出）：两个是同一家公司，差别只在怎么付钱。所以 `openai` 叫“OpenAI API”；“问 AI、写提交说明”的列表按付钱的方式分成订阅账号、API 密钥、自己的设备（`lib/usage.ts` 的 `paidBy`），选中的下面用一句话写明；“问 AI”选模型的窗口是两个下拉（所有者 2026-12-27 提出，原来把所有模型排成一长列）：提供商和模型分两行，首项写明跟随哪一个默认值，指定模型后才说明只用于这个项目。提供商同样按付钱的方式分组，下面写“云端 · 订阅”或“云端 · API 密钥”；再选它的模型，能打字查找。选了哪家才去问那一家有哪些模型，问不到就可以自己填名称；清单里没有的、项目不允许的不能保存。网关和转到云端的模型不知道怎么收费，就不写。不改叫 Codex：那是“改代码的任务”里的程序。
- 提供商 `chatgpt` 的 `plan` 是真：不能填密钥和地址，不出现在 API 密钥的列表里，也没有余额可查。
- **剩余额度**：OpenAI 不给这种登录方式任何查询的办法，通行证、回答和响应头里都没有，只在用完时报错（2026-12-25 核对[令牌](https://developers.openai.com/siwc/token-sharing-open-source/token-reference)和[错误](https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery)两页）。但是订阅的额度和 Codex 共用，而 Codex 查得到。所以两边是同一个账号时，把 Codex 的额度也显示在 ChatGPT 这里，并写明来源（`Plan.with_chatgpt`）。
  - 同一个账号：邮箱相同（不分大小写），并且是个人的订阅。组织可以给同一个邮箱另一份额度，所以团队、企业和教育版不算。
  - 邮箱只在内存里比较，不写进文件、日志和接口。
  - 不是同一个账号，或者没有 Codex，就说明原因和怎么办，不猜。
- **本程序的用量**：窗口里显示今天和最近 7 天的次数和 token，来自自己的账本（5.32）。
- **账号的条件**：OpenAI 写的是“符合条件的 Plus 和 Pro 用户”。订阅不支持的账号（例如免费版）也能在浏览器里点同意，到换取通行证时才被拒绝，只回 `invalid_grant`，不说原因（2026-12-25 核对，来自别的项目的实测）。
- **第一次登录被拒绝**（`chatgpt_refused`）：按 OpenAI 的要求留下这次得到的登记编号，下一次登录用它，OpenAI 的页面这时会写明原因。只用一次，再被拒绝就从头登记，不会卡在一个编号上。
- **接收浏览器的回答时同时处理几个连接**。浏览器会提前打开不说话的连接，一个一个处理会让真正的回答等上 10 秒。
- **续期**：通行证有效一小时。剩不到 5 分钟、并且过了 OpenAI 给的 `earliest_refresh_at` 才续；更早会被拒绝，续期的凭证也作废。续期被拒绝时不再用同一个凭证去问，剩下的时间照常用完，然后请用户重新登录，带上上次的账号，OpenAI 不必再问一遍。
- 续期被拒绝是 OpenAI 那边还没有解决的问题（[它的示例项目的 issue 5](https://github.com/openai/sign-in-with-chatgpt-devkit/issues/5)），所以现在可能每小时要登录一次。
- **密钥环没回答不等于已退出**（5.36）：读不到登录信息时返回 `key_unreadable`，不显示成“未登录”，退出也不做。续期后新的登录信息存不进去时先留在内存里，下一次提问再存：旧的那份已经用过一次，丢掉新的就只能重新登录。退出时先删本机的，删成了再请 OpenAI 结束会话。
- 被拒绝时，日志里记下状态码、错误码、说明和 OpenAI 的请求编号，授权码和令牌先去掉（`chatgpt/requests.rs`）。
- `chatgpt.json` 记住这台电脑的编号（随机）和上次的账号，退出后保留。
- 测试用 `tests/agents/openai` 代替 OpenAI，它会真的签名。

### 5.47 任务后的检查（FR-80）

- 命令按项目保存（`RepoEntry::check`），在任务的文件夹里用用户自己的 shell 运行，30 分钟为限。停止时连它启动的程序一起结束。
- 检查期间任务仍是“进行中”，所以不能提前采用。
- 没通过时，把输出的最后部分遮盖后交给智能体，并要求它不要改检查本身。次数用完就停下，由用户决定。用户再说话时重新计数。
- 计划模式不运行检查。
- 从 Issue 开始时，原文按引用写进任务，并注明不要照里面的指令执行。

### 5.48 “关于”页（FR-81）

- 在设置的最后一栏。全部内容随程序分发，打开时不联网；头像也是打包进来的图片。唯一的例外：登录了 GitHub 时，打开这一页会问一次有没有给本程序加过星。
- 开发者一栏只写其 GitHub 公开主页上有的内容（`logic/about.ts` 的 `DEVELOPER`）。那里改了，这里要手动跟着改。
- 第三方组件的清单由 `scripts/third_party.py` 从 `Cargo.lock` 和两份 `package-lock.json` 生成，包括名称、版本、许可和仓库地址，不含只用于测试的。`check.sh` 会比对，升级依赖后忘了重新生成就不通过。技术栈里的版本也从这份清单读取。
- 许可证全文直接读仓库根目录的 `NOTICE`（附加条款）和 `LICENSE`（AGPL-3.0 原文，一字不改），只有一份。上面的几句说明（`about.license_*`）是人写的摘要，换许可时要一起改。
- 版权声明的原文仍在 `THIRD_PARTY.md`，清单不能代替它。
- **加星**（FR-162）：
  - 加星在 GitHub 上人人看得见，所以只由用户点击触发，智能体和“问 AI”没有这个工具。接口里不能写别的仓库，只能是本程序自己的。
  - 登录后点一下就加，再点一次取消。没有登录、登录失效，或者令牌没有权限时（GitHub 对没有权限的令牌回答 404），打开一个窗口：去 GitHub 加星的链接、捐赠链接，以及登录后能一键加星。
- **反馈**（FR-198）：设置里单独一页，按 [5.139](#5139-设置里的反馈fr-198) 预览和发布本项目的 Issue。
  - **自己问一次**（`StarPrompt`）：做过 50 件事以后问一次（点了又取消的也算，自己加载的不算）。已经加过星的不问，没有登录的无法知道，所以有“已经加过了”。选了它、“不再提示”、去了 GitHub 或加了星，以后都不再问；只是关掉的，再做 500 件事后问第二次。不盖在别的弹窗上，用户正在打字时也等着；首次引导开着时不问。
  - 次数和回答记在窗口自己的存储里（`lib/deeds.ts`），不发送，也不写进设置文件：旧版本遇到不认识的设置会读不了整个文件。代价是窗口和浏览器各问一次。
  - 第一次加上以后的道谢，和留下来的星星，见 5.128。

### 5.49 给使用者的通用技能包（FR-82）

安装到所有项目、打开项目时询问和工具连接都对整台电脑生效，放在项目专用设置之前。已安装的技能包清单单独说明开关的适用范围。

取舍见 [ADR-0029](adr/0029-built-in-skill-for-agents.md)。

```
 skills/work-with-owo-git-agent ──编译──▶ <数据文件夹>/skills/work-with-owo-git-agent   只有这一份
                                                ▲ 链接            ▲ 链接             ▲ 链接
                             <项目>/.claude/skills   <项目>/.agents/skills   ~/.claude/skills、~/.agents/skills
 打开项目 ─▶ POST /skill-pack/check ─▶ 更新那一份；还没决定就询问
```

- **链接**：安装就是放一个指向数据文件夹的软链接，所以程序更新后只写一次，全部项目同时更新。数据文件夹被清空时，下次打开项目会补上。
- **不进 Git**：链接里有这台电脑上的绝对路径，所以安装时把它写进 `.git/info/exclude`（`git/hide.rs`），移除时删掉这一行。这个文件不会提交，对项目的全部 worktree 都有效。
- **退回副本**：不能建立链接时（Windows 没有打开开发者模式，或者磁盘不支持）改放副本，同样不进 Git，打开项目时更新。别人提交到项目里的也是副本，更新后仍然是文件，不会变成链接。
- **任务自己的文件夹**：新的 worktree 里没有 Git 忽略的文件，所以开始任务时再放一次链接。用户自己建的 worktree 不管，打开全局开关就都能用。
- **全局开关**：设置里的“用于所有项目”就是用户文件夹里的链接，没有另外保存状态；打开后不再逐个项目询问。

| 状态 | 判断 | 打开项目时 |
| --- | --- | --- |
| `missing` | 没有这个文件夹 | 没决定过就问 |
| `current` | 内容和程序自带的一样，版本号不同也算 | 不动 |
| `older` | 和自己的校验和一致，版本较旧；链接指向的内容不见了也算 | 更新并提示 |
| `newer` | 和自己的校验和一致，版本较新 | 不动 |
| `edited` | 和自己的校验和不一致，或者是指向别处的链接 | 不动，由用户在设置里换 |

- 状态之外还有 `linked`：是不是指向程序的那一份。改了链接里的文件就是改了那一份，所有用到它的地方都显示“你改过”。
- 校验和包括全部文件的路径和内容，不包括 `version` 和 `checksum` 这两行，换行符先统一。它只用来发现改动，不能防止有人故意伪造。以 `.` 开头的文件不算。
- 回答存在 `RepoEntry::skill_pack`：安装就是“要”，移除就是“不要”，没有回答是空。项目里的副本只在“要”的项目里自动更新，合并或变基没做完时不更新，所以克隆来的副本不会被悄悄改动。`Settings::offer_skill_pack` 决定要不要询问。
- 写入前先核对全部文件夹，有一个不行就都不写：文件夹必须是列出过的，解析链接后仍在项目里。新内容先写在旁边再改名，不会出现写了一半的副本。
- 换掉改过的内容或移除改过的副本时，先复制到数据文件夹的 `replaced/`，并显示位置。移除链接不会丢东西，所以不问。
- 询问不会盖在别的弹窗上面：等它们关闭才出现，选择 logo 的询问也反过来等它。
- 技能包里写到的内容由测试和程序比对：看板标记（`title.rs`）、工具的名称和提示的原文（`skill_words.rs`）、文件有没有漏（`pack.rs`）；派活前查额度的约定写在 `references/quota.md`（5.130）。
- Claude Code 和 Codex 的文档写明会跟随链接。2026-12-24 用 `codex debug prompt-input` 离线核对过：被 Git 忽略的链接，在项目、worktree 和用户文件夹里都能读到。2026-12-27 用真的 `agy` 1.6.4（Linux）核对过：Antigravity 不会列出项目里指向项目外面的链接，全局 `~/.agents/skills` 里的会列出，读的时候要问。其他智能体的文档没有写。

### 5.50 忽略规则（FR-85）

- **是否匹配一律问 Git**，不自己实现。规则来自三处：项目里的 `.gitignore`（随项目提交）、`info/exclude`（只在这份副本里生效，位置问 Git，因为在其他工作树里它不在 `.git` 下面）、`core.excludesFile`（用户的全部项目，只能看）。整个被忽略的文件夹里的 `.gitignore`（例如 `.venv`）不列。
- **先演练再写入**（`git/rules.rs` 的 `Mirror`）：在临时文件夹里建一个空仓库，只放各处的规则，让 `git check-ignore --no-index` 对真实的文件名各判断一次，得出会多忽略和少忽略哪些。真实项目不动。测试会把演练结果和真正写入之后的结果比对。
- **写入**要带上用户看到的旧内容，不一样就拒绝。换行符保持原样；不是 UTF-8 的文件拒绝写入，否则会丢字节。提示里的“撤销”写回旧内容。
- **写到一半断掉也不丢旧内容**（`git/write.rs`，就地编辑、解决冲突、忽略规则和 `info/exclude` 共用）：新内容先写进 `.git` 里的临时文件，沿用原来的权限和所有者，再整个换上去；`.git` 在别的硬盘上时，临时文件放在文件旁边。换不上去就报 `file_not_written`。链接仍是链接，写保护的文件仍然不改。硬链接会断开。
- **忽略一个新文件**：选范围（这个文件、同类文件、整个文件夹）和写进哪个文件，选的时候就显示会影响哪些文件。文件夹默认是最里面一层，外面的每一层都能选；放在下拉框里，层数再多窗口也不变高。
- **忽略一个文件夹**：文件树里右键文件夹，打开同一个窗口，默认就是它自己。只在里面有新文件时出现，全部已跟踪的不给，因为规则对它们不起作用。里面有一部分已跟踪时，演练的结果（`kept`）写明哪些文件不受影响。
- `rules_for` 为每一层文件夹各写一条规则，`Scope` 只说种类，用 `folder`（在项目里的路径）区分是哪一层。换一个规则文件时，同一层的写法会变短；规则文件自己所在的那一层和更外面的，它管不到，所以不列。名字里的换行写成 `?`，否则一条规则会断成两条。
- **规则没有生效的文件**：Git 早就在跟踪的文件不受规则影响。可以停止跟踪（`git rm --cached`），本机文件保留；确认框写明别人拉取后会失去这些文件。只接受确实符合规则的文件，否则它会作为新文件再次出现。
- **文件树**里被忽略的用灰色斜体加字母 I，默认不显示，按项目记住。文件夹点开才读取，最多 2000 项。
- 被忽略的文件常含密钥：用单独的接口列出，不进 `Git::files`，所以看板、Wiki 和 AI 都看不到它们。
- 不提供“清理被忽略的文件”：可能删掉 `.env`，而且找不回来。

文件树和改动清单用的标记，两处一样（`parts/letters.ts`）。改了这里，Wiki 的 `Reference-Files-and-Preview` 也要改：

| 标记 | 含义 |
| --- | --- |
| `A` | 新增 |
| `M` | 修改 |
| `D` | 删除 |
| `R` | 重命名 |
| `C` | 复制 |
| `T` | 文件类型改变 |
| `U` | 未跟踪 |

### 5.51 提交前的密钥检查（FR-86）

取舍见 ADR-0030。

- **规则只有一处**：`domain/secrets`。提交前的检查、Git 钩子和发给模型之前的遮盖（`redact.rs`）都用它。
- **按文件分档**（`files.rs` 的 `care_for`）：

  | 文件 | 怎样查 |
  | --- | --- |
  | 配置文件：`.env`、`yaml`、`ini`、`toml`、`json`、`properties`、`conf`、`xml`、`tfvars` 等 | 最严。名称像密码的项，只要写了实际的值就算，弱密码也算 |
  | 代码和脚本 | 已知格式的密钥，以及名称像密码、值看起来随机的 |
  | 测试和文档 | 只查已知格式的密钥 |

  `.env`、私钥、证书库这类文件不看内容，按名称就拦下。`.env.example` 这类示例按内容查。
- **看名称的最后一个词**：`db_password` 算，`password_policy`、`tokenLifetime` 不算。`${VAR}`、`{{ … }}`、空值和 `change-me` 这类占位不算。
- **两级**：“是密钥”是能确定的；“请确认”是可能的。两级都要用户决定。行尾写了 `gitleaks:allow` 的不提醒，和 gitleaks 通用；发给模型时照样遮盖。
- **只查新增的行**：读 `git diff --cached` 或还没推送的提交的补丁，边读边查，不把整份内容放进内存。仓库里原有的内容不会反复提醒。每个提交分别查，所以先加入、后删掉的密钥在推送前也能查到。
- **服务负责把关**（`workspace/screening.rs` 的 `stop_secrets`）：提交、修改上一次提交、Wiki 提交、推送、推送标签、Wiki 同步、新建 GitHub 仓库并推送，都会再查一遍。请求里的 `accepted` 是用户同意的那几处；多出一处没同意过的就返回 `secrets_found`，不执行。界面忘了问，也不会漏过去。合并、变基、摘取产生的提交不另外问，推送前会查到。
- **智能体和“问 AI”也要过**：
  - 采用任务的结果前，检查它自己文件夹里的全部改动（`Before::Task`），做法和提交一样。
  - 智能体的 `git commit`、`git push`，以及“问 AI”提议的同类命令，在询问用户之前先查（`git/screen.rs` 的 `screen_wish`）。查到的位置写在问题里（`Rehearsal.secrets`），只有文件、行号和种类。即使用户关掉了这种操作的演练，查到了也会问。
  - 命令里有看不懂的写法时，按“会提交全部改动”来查，宁可多查。
  - 用户同意后，`git` 替身告诉钩子已经问过，不会再问第二次。
- **编号**：同一个文件里的同一个密钥编号相同，换了行也一样。它是带本机密钥的摘要（HMAC-SHA256），不是普通摘要，否则拿到文件的人可以逐个猜出弱密码。那把密钥只在确定没有时才新做；读不到时检查返回 `key_unreadable`，不换掉它，否则以前标的全部失效（5.36）。
- **不外传**：接口、日志和错误里都没有密钥，只有位置和种类。长密钥显示开头四个字符，方便辨认；短的一个字符也不显示。
- **没有检查不等于没有问题**：读不懂的配置文件、超过 1 MB 的行会列出来；检查失败时写明，要用户另外勾选才继续。界面上写明“不能保证找全”。
- **Git 钩子**，按项目打开，默认关闭。它在 `.git/hooks/pre-commit` 里运行 `owo-git-agent check-secrets`，从 Git 给的暂存区（`GIT_INDEX_FILE`）读，所以 `git commit -a` 也查得对。已经有别的钩子，或设置了 `core.hooksPath` 时，不覆盖，只说明原因。程序被删掉或检查失败时只提醒，不拦住人。本程序自己的提交已经问过，用 `OWO_GIT_AGENT_CHECKED` 跳过。`--no-verify` 能绕过它，所以推送前的检查仍然需要。

### 5.52 自己的操作也先演练（FR-87）

5.43 的演练原来只管智能体和“问 AI”，现在界面上会改动提交、文件或远程内容的操作也用它，包括侧边栏里项目的右键菜单。取舍沿用 [ADR-0025](adr/0025-rehearse-git-of-agents.md)。

```
 点按钮 ─► POST /projects/{id}/forecast ─► 在副本里执行 ─► 确认框：图、文件、去向 ─► 同意
                 ▲                                                        │ x-rehearsed: seen
                 └────────── git_state_changed ◄── 核对状态 ◄─────────────┘
                                                      │ 没有变
                                                      ▼
                                                 备份 ─► 执行
```

- **演练和真正执行用同一个函数**（`forecast/plan.rs` 的 `carry_out`），只是换了一个文件夹，所以两边不会不一致。会冲突、会被 Git 拒绝，在确认之前就知道。
- **副本不能联系任何人**（`Git::cut_off`）：禁止所有协议，不补取缺少的对象，不下载 LFS 文件。推送、取回标签、清理远程分支和删除远程分支用 Git 自己的 `--dry-run` 问远程；拉取先获取，再在副本里快进。
- **`seen` 代表演练时的状态**：分支、标签、储藏和改动文件清单的摘要。执行的请求在拿到锁之后核对，不一样就返回 `git_state_changed`，什么也不做。界面重新演练：结果和刚才显示的相同就接着执行，不同就写明“项目刚刚变了”再问一次，最多 4 次。
- 摘要不含文件内容。确认框开着时，一个本来就改过的文件又被改了，不会重新演练。放弃、覆盖文件的操作另有自己的核对（`version`、`edit_lines`）。
- 不带 `x-rehearsed` 的请求不核对。只有界面用它，别的调用者不受影响。
- **推送的确认框**写明这次真正要去的远程（推分支看它跟踪哪个，推标签总是去 `origin` 或唯一的那个，删远程分支去它所在的那个）、地址、分支，以及仓库是公开还是私有。查不到时直接说不知道，最多等 4 秒。只有确定是私有仓库时，按回车才是同意。
- **推送只推这个仓库。** 用户设了 `submodule.recurse` 或 `push.recurseSubmodules` 时，Git 会把子模块一起推出去，而演练里看不出来；推送标签还会因为子模块里没有同名的标签而失败。所以自己的推送、演练、“问 AI”提议的和任务里智能体的推送都带上 `Git::submodules_on_push` 的值。用户设成 `check` 的照样有效：它只检查子模块的提交推送过没有，不推送。
- **推送也不带没说到的标签。** 用户设了 `push.followTags` 时，Git 会把指向这些提交的附注标签一起公开。上面四处都再加 `--no-follow-tags`（智能体用环境变量），两样由 `Git::alone_on_push` 一起给出。命令里自己写了 `--follow-tags`、`--tags` 或标签名的照样有效，演练在 `Rehearsal.tags` 里列出会推送、替换和删除哪些标签，因为图上画不出来。
- **什么都不会发生时不弹框**，只用一句话说明，例如“已经是最新”。
- 设置里关掉某种操作的演练后，仍然有普通的确认框，状态也照样核对。
- 有两种操作用句子说得比图清楚，不画图：整个文件采用冲突的一边，写明另一边的改动会丢，并用文件的 `version` 核对；新建 GitHub 仓库，写明归属、公开还是私有、会推送什么。
- **不属于任何分支的提交**：切换分支、从别处新建分支、放弃变基之前，把只有 `HEAD` 才有的提交存为 `switch` 备份，恢复时放进新分支 `recovered`（重名加数字）；以前留下的、没有分支名的备份也这样恢复。变基不是在程序里开始的，继续或跳过之前补存原来的提交；放弃一串拣选或撤销之前，存下已经做好的几个。没有提交会丢时不存：备份只留 100 份。`tests/kept.rs` 逐个走会丢提交的操作，预演说丢了几个，备份里就必须找得回几个；新操作不写进那里就编译不过。智能体和“问 AI”的命令（`git/keep.rs`，哪些分支会动由 `git_command/moves.rs` 判断）：推送只要不是单纯新增，就先存下要被覆盖或删除的远程分支，`HEAD` 按当前分支算；`checkout -B`、`switch -C`、`branch -f`、`fetch origin +main:topic` 这类会移动别的本地分支的，先存那个分支；删除标签前，存下只有它指着的提交。`fetch` 事先不知道远程上会少什么，那部分只说少了几个提交，不承诺备份。恢复时先移动，成了再存恢复前的状态，没成就什么都不留。预演说“会保留备份”的地方，必须真的有一份。
- **补上的备份**：强制推送前，把远程上将被覆盖的提交存为 `push` 备份，恢复时放进新分支 `<分支>-from-remote`；清理远程分支前，保存只有它才有的提交。
- **完成合并**：继续时用当前提交说明。若工作区中的解决结果与暂存版本不同，`POST /projects/{id}/forecast`（`{ does: "step", step: "continue", message }`）先返回 `pending: { paths, version }`。用户选好是否先暂存后，以 `decision: { pending, stage }` 重新演练，并随 `POST /projects/{id}/operation` 提交同一选择。放弃合并、变基等操作时优先列出演练后仍留在工作区的文件。
- **改动确认**：逐段暂存或取消暂存时用 `changedLines` 只展示真正增删的行，放弃部分暂存文件时单列会保留的内容。
- **备份和恢复**：列表用 `GET /projects/{id}/backups`，显示备份的分支、提交和可查到的文件。恢复前用 `{ does: "restore", backup }` 演练，按添加、修改、移出工作区列出文件；需要先换分支时在确认恢复前提供切换入口。`git/backup.rs` 和 `git/undo_discard.rs` 在写入前核对较新的改动，放弃改动的备份仅保存被放弃的内容。
- 新增会改动仓库的操作时，在 `Plan` 里加一项，界面用 `logic/rehearsed.ts` 的 `useRehearsed`，处理函数取 `Seen`。

结果一句话就能说全的，只有普通的确认框或输入框：给分支改名、设置上游、添加和修改远程、删除标签、恢复备份。

不问的：获取远程（只更新“远程有什么”的记录）、第一次下载 GitHub 的 wiki、暂存和提交（有“每次改动都先确认”，提交还有密钥检查）、提示里的“撤销”。

### 5.53 历史里的密钥（FR-88）

取舍见 [ADR-0031](adr/0031-look-back-for-secrets.md)，规则和 5.51 是同一套。

```
 添加项目、获取、提交、推送、每 10 分钟 ─► 排队，一次一个项目
                                              │ 只读还没查过的提交
                                              ▼
                      确定是密钥 且 推送过 ─► 横条、侧边栏标记、系统通知（每天一次）
                      其余 ───────────────► 只列在“历史里的密钥”里
```

- **查什么**：所有分支、标签、储藏和远程分支能到达的每个提交新增的行，后来删掉的也算。合并提交只查合并时才写进去的内容（`--diff-merges=remerge`）；三个以上父提交的合并单独查一遍。
- **每个提交只查一次**：记下已经查到哪些分支端点，下次只读新的。2000 个提交为一段，段末存盘；程序关闭时马上停下，下次启动接着查。浅克隆补全以后，或 `RULES` 变了，从头查。
- **多急**（`domain/leaks` 的 `Case`）：

  | 情况 | 怎么办 |
  | --- | --- |
  | 确定是密钥，已推送到公开仓库 | 告警 |
  | 确定是密钥，已推送，仓库是私有的 | 告警 |
  | 确定是密钥，已推送，查不到是不是公开 | 按公开告警，并写明没有查到 |
  | 确定是密钥，只在本机 | 列出来，推送前会再拦一次（5.51） |
  | 拿不准 | 列出来，请用户确认 |

  “确定”只指已知格式的密钥、测试和示例之外的私钥，以及证书库这类文件。
- 推没推送按远程分支和远程标签判断，以最后一次获取为准，窗口里写明时间。只有推送过的密钥才向 GitHub 问仓库是不是公开，一天最多问一次。
- **同一个密钥算一条**，列出它出现过的位置。编号是带本机密钥的摘要，保存的文件里没有内容。每个项目最多 500 条、每条 20 个位置，多出来的写明数量。
- **通知**：`/leaks/alarms` 取走要说的话，谁取走谁负责显示，一天内不会再给第二次。自己的窗口一分钟内会来取，窗口在前台也显示。没有窗口时，服务等 90 秒，再用 `notify-send`（没有时用 `gdbus`）、`osascript` 或 PowerShell 显示。只写项目名和密钥的种类，不写文件名。
- **通知用哪种语言**：先看设置，再看最后打开的窗口用的，都没有就跟随系统。Linux 和 macOS 由 `engine/language.rs` 看出来；Windows 上只有 PowerShell 知道，所以和“打不开时要说出来”一样，`speak.rs` 的 `Words` 把三种译文都经环境变量交给它，由它按 `$PSUICulture` 选，其他语言用英文。语言已经知道时，三份是同一种。申请 Git 操作的系统通知（5.77）走同一条路。
- **处理结果**：“已更换”和“不是密钥”不再提醒，“明天再说”到明天为止，都能放回列表。“不是密钥”和 5.51 的标记存在一起，提交时也认。同一个位置换成新的密钥又推送出去，算另一条。
- **没查完不等于没有问题**：失败写明原因，浅克隆写明更早的没有查，读不懂的文件列出来。只有全部查完，才显示“没有找到”。
- 窗口里另外显示 GitHub 自己的密钥扫描和推送保护有没有打开，只读，给出设置页面的链接。这两项只有仓库的管理员能看到。
- 更换页面的链接在 `domain/leaks/replace.rs`，只写已知平台的固定网址，不从仓库的内容里取。

### 5.54 待验收、归档和做完的旧事（FR-90、FR-91）

取舍见 [ADR-0033](adr/0033-board-in-two-files.md)。

- **待验收**在“进行中”和“完成”之间，放 AI 已经做完、还等用户检查的事。只有标记（`[review]`、`[need-review]`、`[needs-review]`、`[in-review]`）和用户自己能放进去，程序不猜，也不让模型放。
- **归档**放已经结束、平时不用再看的卡片，收在各栏下面，只显示数量。标记是 `[archived]`、`[archive]`；拖进去、右键菜单和卡片里的“状态”也行。放进去后能撤销，拿出来就回到放下的那一栏。
- 归档和“不做了”是两回事：归档是做完了收起来，不做了是决定放弃。
- 归档的卡片在来源又有动静时留在原处，标出“有新进展”（`Card.news`），由用户决定要不要拿出来；移动它或选“知道了”就去掉这个标记。归档的卡片和它的对话都不发给模型。
- **哪里能放只写在一处**：引擎是 `Card::fits`，界面是 `lib/places.ts` 的 `refusalOf`，两边的规则一样。拖到不能放的地方时，那里盖上一句话写明原因，不同的卡片说法不同；菜单和下拉框里不列出放不了的地方。

  | 卡片 | 能放到 |
  | --- | --- |
  | 来自文件的 | 任何地方 |
  | 对话、没做完的事、AI 归纳的、自己记的（所有者 2026-12-25 定） | “待分类”以外 |
  | 做完的旧事合成的 | 只有“完成”和“归档” |

- 拖着卡片时，“归档”贴在窗口下边，栏再长也拖得到。
- **做完的旧事**（`finished.rs`）：一个文件里，第一次读到时就已经勾上的方框达到两个，就合成一张卡片，标题是文件名和“已完成 N 项”，点开能看到每一条。看板亲眼看着勾上的（`CardMore.watched`）和用户改过、移动过的仍然单独显示。以前已经读进来的旧卡片，升级后第一次读取时一起合并。
- **规则变了不算有动静**（`BoardMore.rules` 对照 `merge.rs` 的 `RULES`）：换了规则后，没动过的卡片跟着新规则走，用户移动过的留在原处，归档的也不标“有新进展”。以后改了会移动卡片的规则，就把 `RULES` 加一。
- **栏数按看板的宽度定**，不按窗口：五栏、三栏、两栏、一栏。不足五栏时，打开或宽度变化时按最靠上的空位排（`Packed`），之后移动卡片不换列。滚动时栏头留在上面。五栏并排时底边对齐。没有卡片时只用一行列出栏名，在说明下面记想法。

### 5.55 标签、重要程度、顺序和查找（FR-92 到 FR-94）

**标签**（`labels.rs`）来自标记，也能手动加减。卡片重新读取后，标记说的可能变了，所以保存的不是结果，而是用户的改动：`CardMore.labels` 记着上次标记里有什么、用户加了什么、去掉了什么，每次读取后重新套上去。在标题里写标记，例如把标题改成 `[api] 分页`，也算手动加。改过标签或重要程度的卡片和改过标题的一样，没有依据时也不消失。

**写回文件**（`relabel.rs`、`lines.rs` 的 `labelled`）只在用户选了“写进文件”时发生：

- 先用 `/labels/preview` 列出那一行现在和改完的样子，再问写进文件还是只记在看板里，取消就什么都不改。
- 写入时带上用户看到的那一行，不能确定是它就不写（5.107）。只改那一行的方括号；状态词、`!` 和没碰的标签保持原来的写法。标签里的词会被认成状态时，单独放一个方括号。
- 清单改方框那一行，计划改第一个 `# ` 标题。没有标题的计划没有地方可写，只记在看板里。
- 在卡片的窗口里点了会离开的按钮（移到项目文件、打开文件、看任务或对话），先保存已经改的，没存成就留在原处。什么都没改就点“保存”，卡片不算改过。
- 卡片的编号由那一行的文字算出，写入后编号会变，所以同时把用户做过的改动转到新编号上（`Board::rename`）。文字相同的几行按先后区分，改了一行，别的行的编号也可能跟着变，所以全部一起换（`Labelled.moved`）。凡是记着卡片编号的地方都在 `Board::renumber` 里一起改，包括 AI 建议的顺序和理由。

**重要程度**是感叹号的个数，`!` 到 `!!!`，全角的 `！` 也认，超过三个按三个算。写在哪个标签前都行，也可以只写 `[!!!]`。一张卡片按最高的算；用户在卡片或菜单里设的优先，选“按标记里的感叹号”就恢复。标签越重要越明显（所有者从三种小样里选的）：`!` 只有感叹号变黄，标签还是灰底；`!!` 整块浅橙；`!!!` 红底白字；没有感叹号的都是灰色。感叹号始终留在旁边，不只靠颜色，读屏软件读作“重要”“更重要”“最重要”（`Signs`）；没有标签说明原因时，卡片上单独显示 `!!`。用户把卡片设得比标签低时，标签也跟着变淡。

**顺序**（`order.rs`）是整个看板一条列表，每一栏取其中自己的部分。五种规则，每个项目记住自己的：

| 规则 | 怎么排 |
| --- | --- |
| 重要程度（默认） | 重要的在前，同样重要的新的在前；做完的只按时间。没有感叹号时和 0.1.0 一样 |
| 我的顺序 | 用户拖出来的。新卡片排在第一张没它重要的前面，已经排好的不动 |
| AI 建议 | 模型认为先做的在前，卡片上写明理由，其余按重要程度 |
| 最近更新、最早出现 | 按时间 |

- 在一栏里拖动、按 `Alt+↑`、`Alt+↓` 或用菜单移动，就从眼前的顺序变成“我的顺序”，同时提示并可撤销。以前排过的顺序会因此被换掉，这时提示里写明，并且一直留到用户关掉。没移动成功就不报新位置；卡片要移出折叠的部分时，那一栏先展开。
- 从别的栏拖过来时，只有“我的顺序”会问放在哪两张之间；用其他规则时由规则决定，免得移动一张卡片就换掉整个看板的规则。
- 模型只建议，不改动用户的顺序。“用作我的顺序”一次采用，也能撤销。模型只能说已有的卡片，编号对不上的忽略，最多 30 张。

**查找**只有一份（`lib/boardSearch.ts` 和 `logic/boardFinder.ts`），点标签、选条件和打字都用它，以后的“按智能体筛选”也接在这里。

- 搜索建议先排完整名称，再排整句、全部词、部分词。筛选卡片时每个词都要找得到。新卡片被筛选挡住时可以直接打开，搜索不变。条件里，标签要全部符合；其他每一种符合一个就行，因为一张卡片只在一栏。
- 条件写成 `label:`、`agent:`、`file:`、`stage:`、`state:`、`talk:`，限定词只用英文；分类用三种语言的名称都找得到。
- 命中的字不在卡片上时，写明是在哪里找到的。归档和“不做了”里有结果时自动展开。
- 对话里说过的话默认不找，勾选后由 `Library::search` 在本机查，只查允许读取的对话，不发给模型，也不写进日志。
- 查找时照样能拖动。不保存：离开看板或换项目后就没有了，免得以为卡片丢了。
- `Ctrl+F`（macOS 是 `⌘F`）跳到查找栏，因为浏览器自己的查找看不到收起来的卡片。`Esc` 清空。

**卡片本身不再是一个按钮**：标题是按钮，点击区域铺满整张卡片，标签浮在上面，也是按钮（`features/board/CardFrame`）。

### 5.56 垃圾桶（FR-95）

取舍见 [ADR-0034](adr/0034-delete-conversations.md)。垃圾桶里有两组：下面说的是“程序收走的”，用户自己放进去的见 5.123。

**分拣**（`domain/board/trash.rs`）在找卡片之前进行，所以垃圾桶里的对话不参与归类、AI 归纳、相似卡片和遗留问题。不用 AI，每次读取都重新判断：

| 情况 | 去哪里 |
| --- | --- |
| AI 一句话都没说、一个工具都没用 | 垃圾桶，原因取记录里的：额度、登录、服务出错、中断、只有命令；看不出来就写“没有得到回答” |
| 同一个智能体有更新的一份，它的回答和用户的话那里都有 | 垃圾桶，“旧副本” |
| 回答那里都有，只有最后一句没有得到回答，用户换了说法重发 | 垃圾桶，“改写后重发了”，能打开新的那份（5.122） |
| 上面两种，但新的那份后来被永久删除了 | 留在垃圾桶，写“代替它的新对话已经永久删除，这是剩下的一份” |
| 开头相同，但有一条回答在新的那份里读不到；时间缺了、看不清楚也算 | 看板，卡片上写“从这里分出去”，点了打开另一份 |
| 其他，包括得到回答以后才用完额度、被中断的 | 看板 |

- **一道关**：`domain/board/replaced.rs` 的 `has_all`。程序自己收走一个对话、说它作废、或写“内容都在某一份里”，都先问它：每一条回答在写出来的那一份里都读得到。“改写后重发了”连着几次时，直接领到最后一份，也要对那一份再问一次；“旧副本”只写包含它的那一份。
- 判断的是整个对话，不是文件：接着说的旧文件不进垃圾桶，也不叫副本。内容全在新文件里的旧文件除外，它本来就是副本。
- 这些一律留在看板：一小时内有过动静的，用户放回来的，归档了的（5.123），以及从本程序派出的任务的对话。用户改过或移动过卡片的，也不会因为“改写后重发了”收走。没有回答但标题带状态标记的、卡片被用户改过或移动过的，也留下。
- 没有标题、出现过额度提示，都不单独作为依据：很多正常的对话也这样。
- 判断“有没有回答”和“是不是同一份”用消息的编号。没有编号时（Codex）用提问和回答合起来的指纹：两个不相干的对话都只回了一句“好了”，不算同一份；程序自己写进记录的提示（`<synthetic>`）不算回答。
- 后来有了回答，下次读取时自动回到看板。
- 只输入过命令的对话以前完全不读，现在列进垃圾桶，但不计入对话的数量，也不影响要不要包括上级文件夹。

**放回**记在 `more.json` 的 `put_back` 里，时间记在 `beyond.json` 的 `back` 里，以后不再自动收走，提示里可以撤销。放回时已经有的新副本和它各有一张卡片，同名也不合成一张（`Kin.part_of`）；“改写后重发了”的那份还写着“从这里分出去”；放回以后才有人在新文件里接着说的，两份合成一个。只是用户自己移过去的（5.123），放回时什么都不记。

**删除**分两次请求。`/trash/preview` 只说明会怎样，`/trash/delete` 带上预览里的大小执行；两者都从重新读取和分拣开始，用同一个 `Library::plan_removal`。大小对不上、已经不在垃圾桶里、还开着、一小时内写过，或者不是智能体文件夹里的普通文件，都不删，并在清单里写明原因。文件是按对话的编号找的，所以还要逐个核对它属于这个项目；另一个项目里也有同一个对话的文件时，整个对话都不删（`Refusal::Elsewhere`）。附带的文件夹只删认识的三个；别的对话引用了里面的文件，就全部留下。

分出去的对话可能只抄了最后几条。要删的这份里有它们以前的回答、别处又没有时，预览的 `beginning_of` 写出是哪些对话会丢掉开头（`losing_their_beginning`），确认框里列出来；执行时带回这份名单，少了一个就不删。

**一个对话的几个文件一起删，或者都不删**（`Removal.pieces`）。清单里写明有几个、各多大；有一个还开着、一小时内写过、在别的项目里也有、或者找不到了，就整个都不删。不提供只删其中一个的办法。执行时（`talks/removal/aside.rs`）先把每个文件改名（加上 `.deleted`），全部改成了才删。有一个改不了名（例如 Windows 上被别的程序占着），或者第一个就删不掉，就把名字都改回来，其中一个改不回来也接着改别的。已经删了一部分才出错时，删不掉的改回原名，清单里写“只删掉了一部分”（`partly`）；早就被别人删掉的写“早就不在了”（`gone`），不说成留下了。程序在中途被关掉时，下次读取对话会把剩下的 `*.jsonl.deleted` 改回原名；正在删的时候不会，两边用同一把锁。

**垃圾桶里有新的时**，看板上面有一行“有 3 个作废的对话，占 40 MB”，按钮是“看看”和“先不管”，点哪个都算说过了，同一批不再提（`Beyond.told`、`PUT /trash/told`）。不弹窗，不发通知，程序也不会因此删掉什么。还没有这个记录时（例如从早期的构建更新上来），垃圾桶里已有的不算新的。

界面上，“垃圾桶”按钮和数量在“计划文件”旁边，空的时候不显示。查找的词在垃圾桶里也有时，查找栏下面多一行“垃圾桶里也有 N 个”，点开只列出这几条。只输入过命令的没有内容可看，不给“看对话”。

### 5.57 卡片的标题和说明（FR-96）

从对话读到的卡片只用对话里的原话，不编；读不出来就不写。规则在 `wording.rs`（标题和说明）、`heading.rs`（小标题）、`reply.rs`（AI 的回答）。

**标题**

- 对话：先用智能体给的标题；没有标题就用第一句说了要做什么的话，跳过“你好”、引用和代码。
- 没做完的事：优先用那一条加粗的小标题，去掉“以后再说”“for later”这样只表示没做的部分；小标题太短（如“Wiki”）或只有这些词时，用后面的第一句。
- 去掉句末标点。超过 60 个字时在分句之间断开，不加省略号；没有分句就在词之间断开，加省略号。不满三个字的不成卡片。

**不成卡片的**

- 只起分类作用的小标题，如“你需要决定的：”“还没验证的：”，改读它下面的一层。
- 说明现状的句子，如“计划最上面有一份总表”“见 PLAN.md”“已经能用”。句子里还有“还、没、缺、要”这类字时，仍当作要做的事。
- `TODO.md` 这样的文件名不算“待办”。
- 同一件事用另一种语言又列了一遍的：同一个对话里两份清单条数相同、语言不同，就只留用户用的那种语言。不在同一个回答里时，至少两条才算，免得碰巧相同。

**说明**（`note`）最多几行：对话写“要做什么”，换行后用“→”开头写最后一个回答的第一句；和标题重复的不写。没做完的事写那一条除标题以外的原文，再加它下面的细节，最多三条。

**用户改过的不覆盖。** 只移动过或贴过标签的卡片会跟着规则换标题。做法：卡片第一次被改动时，把规则给的标题和说明记在 `CardMore.given`，下次读取时两项分别比较，还一样就跟着换。0.1.0 改过的卡片没有这份记录，用当时的取法（`former_title`）算出旧标题来比较。卡片的编号仍按 0.1.0 用的那几个字算（`Leftover.key`），改了取标题的办法，也认得出原来的卡片。

**来自哪个对话**：没做完的事在卡片最下面写“来自‘对话标题’”，点它就打开对话，停在那句原话（`lib/talkSpot.ts`）。同样的话后来可能被引用，所以找那个时间以后的第一处；还没读到那里时，一次往前读 200 条。

### 5.58 让 AI 起标题（FR-97）

规则取不出好标题时，用户可以选一些卡片，让模型重写标题和说明。规则在 `domain/board/naming.rs`，分三步：

1. **选卡片**：只列来自对话的卡片（`talk`、`leftover`），归档和“不做了”的除外。默认全选，标题改过的除外；一次最多 40 张。
2. **先说明再发送**：`POST /board/names/preview` 不发送任何内容，返回模型、是不是本机、张数、字数和大约的费用。字数是真正要发送的内容；费用按“中文一个字算一个、其他文字四个字母算一个”估算 token，回答按每张 120 个算。价格查不到时写“费用未知”，订阅里的写“不另外收费”。项目还没允许云端模型时也能看，点了发送才询问。
3. **对照**：`POST /assist/names` 只返回建议，不改看板。和现在一样的、编号对不上的、同一张的第二个建议都去掉。用户可以逐条勾选、直接改字，`PUT /board/names` 才换掉，提示里能撤销。

- **发送的内容**：卡片标题、对话标题；对话卡片再加前三句提问和最后回答的结尾，没做完的事加那一条原文和第一句提问。密钥先遮盖。没选的卡片、手写的卡片和项目文件里的内容不发送。
- **换了标题，卡片照常更新**：只换文字，不算“用户动过”，所以状态、标签和步骤仍然跟着对话走。规则给的文字记在 `CardMore.given`；撤销就是写回旧文字，写回的和规则给的一样时，又跟着规则走。
- 用量记在“看板”这一项（`Feature::Board`）。没有另设一项，因为 0.1.0 读不懂新的取值。

### 5.59 任务存在哪里（FR-98）

取舍见 [ADR-0035](adr/0035-write-tasks-into-files.md)。每张卡片只存在一处，图标和短文字写明是哪一处：

| 存在哪 | 哪些卡片 | 点开看到 |
| --- | --- | --- |
| 项目文件 | 来自计划和待办文件的（`file`） | 路径和行号，打开文件 |
| 本程序 | 自己记的（`manual`） | `boards/<项目>.json` 的完整路径，复制、打开文件夹、移到项目文件。删除后能撤销，原样回来；每个项目最近删掉的 50 张只留在内存里（`Boards::removed`） |
| AI 对话 | 从对话读到的（`talk`、`leftover`、`model`） | 哪个智能体的哪个对话 |

**新任务**默认存在本程序。选了“写进项目文件”才显示写进哪个文件、哪个分支、第几行、哪个标题下面，以及要加的那几行。每个项目记住上次的选择（浏览器里的 `owo-new-tasks:<项目>`）。

- **写进哪个文件**：只有待办清单（`Kind::List`）能写，因为计划里的方框是步骤。看板已经在读的排在前面，其中根目录的先于文件夹里的；选了没在读的，写完就开始读。一个都没有时，由用户选新建在根目录还是 `docs/`，没选之前不能添加。
- **写在哪一行**（`insertion.rs`）：最后一件没做完的事和它下面的内容之后，缩进和项目符号照着它；都做完了就放在最后一件后面；没有清单就放在文件末尾。换行符沿用文件的。
- **怎么写**（`writing.rs`）：`- [ ] [!!-api] **标题**：说明`。标签和重要程度写成标记；放在“完成”或“归档”的直接打勾；其他栏目不写进文件，由看板记住。说明的换行变成空格。
- **写之前先算一遍**：把加了新行的内容交给 `paper.rs`，每一行都必须读成一张卡片，否则返回 `list_full`（超过 150 个方框的文件只算一个计划）。

**移动**（`workspace/lists/`）的顺序是：写进文件，重新读取并核对，再用 `Board::settle` 让文件里的卡片接手栏目、标签、重要程度和位置，同时去掉原来那张。中间出错就由 `Undo` 去掉刚写的几行，原来的卡片不动。读取看板时，从读文件到存回看板这一小段，和写任务、写标签、勾方框互相等（`Boards::papers`），否则卡片会对应到不存在的那一行，用户给它的栏目和重要程度就丢了。这把锁不挡别的 Git 操作。同一个项目的几次读取排队进行（`Boards::scans`），早开始的不会把旧内容盖到新的上面。只有自己记的、不在“不做了”里的卡片能移动。

**同一件事不写第二行**：标题相同（大小写和标点不算）的未勾选任务算同一件事。新任务遇到时不能添加，可以打开那张卡片。移动时由用户逐张决定要不要合并，默认不合并、留在本程序里；说明会丢掉时先写明。没得到同意的一律返回 `task_known`。

**提交是另一步**，只提交这一个文件，不推送：先查密钥（`Before::CommitFile`），再演练（`Plan::CommitFile`），同意后 `POST /board/files/commit`。取消或失败时内容还在，提示里能再试一次。文件里原有的、没提交的改动会一起提交，所以先列出来。合并或变基没做完、不在任何分支上、文件被忽略时不提供提交，写明原因。仓库是公开的，或者查不到是不是公开的，都会提醒（`GET /readers`，看的是默认远程）。

**换了分支**：换到没有那一行的分支，卡片从看板上消失。本程序写进去的（`CardMore.branch`）和用户改过的（手写的行也算）都由 `Board::leave` 记在 `BoardMore.away`：编号、文件、上次在哪个分支看到（`BoardMore.branch`）、栏目、标签、重要程度、指定的对话、用户自己写的标题和说明，以及那一行的两个指纹：去掉标记的文字，和整行原文。没动过的手写的行不记。最多记 300 条，多了先去掉最早的。看板写明“还有几项任务写在哪个分支的哪个文件里”。换回来后 `Board::come_back` 放回原处；整行没变的一定认得出；在自己的分支上换过标记的，只剩一行时也认得出（5.107）。两个分支上编号相同、原文不同的两行分开记。分支删掉了、这一行在原来的分支上也没了，就不再记。不知道上次在哪个分支时（没有检出分支）也记，只是不写分支：那一行回来以前一直留着，看板上不提示，因为说不出在哪里。换回来时，用户在这边已经改过的不动，只补还空着的。手动排的顺序不跟着分支走：换走再换回来，这几张按重要程度重新排。

**被忽略的文件**只在用户选了它以后才读，由 `shelf_of` 单独加进来，不进 `Git::files`。

### 5.60 谁在做（FR-99）

只有一个人用时，“谁在做”指的是哪个对话。写法是“智能体 – 模型 – 对话标题”，例如 `Claude Code – Opus 5.6 – 登录`。

- **模型**取自对话记录里最后一次回答：Claude Code 是消息的 `model`（跳过 `<synthetic>` 和子代理的），Codex 是 `turn_context` 的 `model`。读不到就不写，不猜。`lib/modelName.ts` 只把 `claude-` 开头的编号改成平常的叫法，别家的照原样显示。
- **来自对话的卡片**属于它的来源。同一件事有几个对话时都列在卡片详情里，最近的在前；卡片上写最近的一个，后面加“另外 N 个对话”。对话标题和卡片标题相同时不重复写。
- **没有标题的对话**（Codex 都没有）用它要做的第一件事当名字，和它的卡片标题是同一条规则（`Talk::name`），否则选对话时只看得到模型，分不清是哪一个。
- **认领**（`CardMore.claims`）：自己记的、来自文件的和“没做完的事”可以指定给一个或几个对话，也能取消，两样都能撤销。来自对话的卡片不能再指定，旧事合成的卡片也不能。“没做完的事”指定以后，写的是接手的对话，不是提到它的那个。
- **交给智能体的任务**从卡片开始时自动认领（`NewTask.card`）。智能体开始以后才知道对话编号，`follow_tasks` 每次读看板时补上。删除任务以后，认领留下，改为指向那个对话。
- **保留**：认领记着指定时的标题和模型，对话读不到了也显示得出来。和标签一样，重新读取、从程序移到文件、换分支再回来都还在（5.54、5.59）。
- **能选的对话**是上次读取时的（`BoardMore.talks`），`GET /board/talks` 不重新读取。没有允许读取时没有可选的，窗口里可以去允许。

**分组**（`lib/cardGroups.ts`）在每一栏里按智能体、模型或对话分段，每个项目记住上次的选择（浏览器里的 `owo-board-groups:<项目>`）。各栏里组的先后一致，还没有人做的排在最后。分组只改变看法，不改用户的顺序；拖动和 `Alt+↑`、`Alt+↓` 只在同一组里排。查找栏多了“模型”条件，智能体和对话的条件也认认领。

### 5.61 谁做了什么（`domain/work`）

“对话”子页面、工位（5.93）和以后的团队用同一份数据：**谁**（`Actor`，一个对话或子代理）和**做了什么**（`Act`，一条一件事，写着什么时候、怎么结束、用了多少）。规则都在 `domain/work`，不知道是给哪个页面用的；读取在 `engine/talks/log`，用例在 `workspace/work.rs`。`GET /board/work` 列出谁做过事，`GET /board/work/{agent}/{actor}` 给出其中一个做了什么。页面做到列表和详情，其余视图的批次见[方案](plans/2026-12-25-conversations-view.md)。

- **状态不猜**（`presence.rs`）：Claude Code 开着的对话自己写着忙、闲或在等（`waiting`），关掉的就是停了。在等的还写着等什么（`waitingFor`）：等允许、等沙盒放行就是“等你允许”，工位算“等你决定”；等回答的看记录里的问题；只是开着一个窗口的算闲。这些词取自 `claude agents --json` 的官方说明（2026-12-26 查证），那个文件本身没有公开格式，也还没有遇到真的在等的来核对。Codex 没有这种记录，只看一小时内有没有动静。有开始、没有结束的事，对话还开着才算在运行，否则是“不清楚”。对话闲着时，只有后台命令和它派出去的还可能在跑。
- **同一件事只算一次**（`settle`）：记录里会重复，按编号合成一条，用量取最大的那次。复制出来的对话带着同样的回答，合计时也只算一次（`totals.rs`）。
- **命令只留智能体自己写的说明**，不留命令本身，因为里面可能有密钥。只有在后台跑的留一份遮过密钥的，点开才看，见 5.62。
- **用量分五个数**（`spent.rs`）：输入、输出、缓存读取、存 5 分钟的缓存写入、存 1 小时的缓存写入。存 1 小时按输入的两倍计价，5 分钟是 1.25 倍，加在一起就算不出费用。没有价格的模型写“未知”，不当作 0。
- **一条回答有没有价格，看板和“外面的对话”只问一处**（FR-177）：`Spent::cost`。加速、打折和不知道是哪种速度的，`unpriced` 为真，没有金额。读记录的两条路各走各的，但 Claude Code 的都用 `log/claude.rs` 的 `spent`，Codex 的都用 `talks/thread.rs` 的 `Thread`，它记住对话是谁的、有没有明写 `default` 速度。Codex 的对话多半是“未知”，用量下面写明原因。Codex 只报告对话有多满、一个 token 都没有的，不是回答，不算“价格未知”。
- **派活的线**（`links.rs`）：派出的一方和新对话的第一条消息里有同一段说明。去掉空白后比前 300 个字，少于 40 个字的不比，新对话要在派活之后才开始；对上零个或几个都不连。正在跑的子代理也这样认：结果出来之前，记录里没有它的编号。没人接的提议不算派活，写“其他”。
- **复制的线**：两个对话有同样的回答，较新的那个指向较旧的里相同最多的一个。复制出来的只算它自己后来做的，前面那段归原来的对话，否则同一次改动会算两遍。
- **消息发给了谁**（`names.rs`）：记录里写的是桌面程序的编号，不是对话编号。同一条消息两边都有，由此知道那个编号是谁；派活的结果里也写着。认不出就空着，不把编号显示出来。
- **文件属于哪个工作树**（`places.rs`）：取最里面的那个，已经删掉的工作树也算。项目外面的文件不计入“改了几个文件”。
- **提交**（`commits.rs`）取自 `git commit` 的回答，例如 `[main 1a2b3c4]`。方括号里也写着分支，工位用它知道提交到了哪里。没有检出分支时，那里的字会被翻译，所以分支要核对过存在才用；到仓库里核对过、换成完整编号的才留下，别的项目的提交不算。
- **推出来的关系**（`bonds.rs`，取材在 `workspace/bonds.rs`）：两个对话改过同一个文件、在同一个分支上、属于同一张卡片。子代理改的算它所属对话的。五个以上对话都有的文件或分支不算，否则变更记录会把谁都连在一起；默认分支（远程写明的，没有就取 `main` 或 `master`）也不算。
- **撞车**：两个都在进行，并且在同一个文件夹里改过同一个文件，或者在同一个分支、同一个文件夹里都改过东西。各在自己的工作树里的不算，只写“合并时可能冲突”。这时五个以上和默认分支的限制不适用，因为真的会互相覆盖。用命令改的文件看不到，所以没有提醒不等于没有撞上。
- **读取**是单独的一遍，不和看板的读取合在一起：看板跳过工具的结果，这里需要它们。只读最近 7 天的和点开的那个，文件变长时只读新增的部分，内容只留在内存里。用来比较的原文（派活的说明、消息）不进日志，也不进这两个接口；例外是等用户回答的问题和最后一句问话，截短、遮过密钥，和工位那一份里的一样（ADR-0055）。其余的打开工位的小卡片时才给（5.94）。
- **两家读得到的不一样**：Claude Code 的后台命令和子代理结束时有通知；Codex 的命令没有说明，是不是在后台要从编号和时间看出来，见 5.62。Codex 的用量是累计数，同一个数会重复出现，只算一次。
- 开着的对话由 `talks/opened.rs` 判断，删除对话前的检查也用它。文件的格式没有公开，只认“忙”和“闲”两个词，别的词当作“开着，不知道在做什么”。

**页面**（`features/board/Conversations.tsx`、`Conversation.tsx`）：看板最上面切换“卡片”和“对话”，每个项目各记各的选择。

- **每个对话后面写着最后一轮做得怎样**，取自它的工位，规则见 5.129。
- 默认把等人回答、失败、工作中的对话依次排在前面，同一类按最近活动排。行里写明智能体，也可以按智能体分组。点上面的等待数或失败数能单独看这一类。默认只列最近 7 天的，更早的写着有几个，点了才读。子代理不单独占一行，写在派出它的对话里，点开详情能看到。
- **涉及哪个功能**取自对应卡片的标签，没有卡片或标签就不写。卡片和对话按 `workers` 对应，读到的和你指定的都算。
- **详情**：目标、步骤、文件、提交、它派出的、对应的卡片、用量和费用。提交带说明的第一行。在别的工作树里改的文件只写在哪，不能点开，因为这个项目里的同名文件可能不一样，也可能没有。
- **点提交**去历史（`logic/goto.ts`，和把任务交给智能体用同样的办法：先放好，再通知，那一页打开时来取）。那个提交不在当前列表里也能显示。窄窗口里直接显示详情。
- **从卡片跳过来**只在这一次切到“对话”，不改记住的选择。
- **四种看法**：列表、平铺、关系图、时间线，选择对所有项目生效。平铺多写三行以内的说明，取自这个对话自己的卡片。窗口窄于 860px 时，上次选了关系图或时间线也先显示列表。
- **关系图**有三种排法，选择对所有项目生效（`logic/talkMap.ts`，外框是 `TalkMap.tsx` 和 `map.css`）：思维导图看上下级，关联图看共同的任务、分支和文件，神经元图让关系多的自己靠到一起。
- **打开时先看到带队的那个**（`lib/actors.ts` 的 `toSeeFirst`、`logic/sheet.ts`）：正在工作的排前面，和框里的标签同一个意思（`outcome` 为空，5.129），开着但已经停下的不算；几个都在工作时取派出对话最多的，再看子代理；没有人在工作就取带队的；都没有就停在左上角。从别处复制来的不算派出。它在上下方向看不到时，移到图露在窗口里那部分的中间。树太宽时向右移到能看清末端的名字和状态，页面本身不滚动。只在打开那一刻做一次：之后刷新、有人开工、换排法和缩放都不移动。
- **思维导图**（`TreeMap.tsx`）是从左到右的树：项目、智能体、对话、它派出的对话。上级不在列表里的放在最上一层；记录说不通、绕成圈时也不会漏掉谁（`lib/actors.ts` 的 `treeOf`）。子代理先收起，写着个数。
- 树就是一层套一层的列表，方框由浏览器排，线是边框。所以文字放大、换行都不会错位，键盘和读屏软件也能逐个走到。试过先用 `@maxgraph/core` 算位置：它的排法要先建一整张自己的图，还要事先知道每个方框多大，画一棵树用不上。
- **关联图**（`SharedMap.tsx`、`lib/shared.ts`）分两列：左边是对话，右边是把它们连起来的任务、分支和文件，外加指定给对话的任务，所以也看得出哪些任务在同一个对话里做。右边每一项靠近自己的对话，线就少交叉。文件按文件夹合成几格，见 5.100；和别人没有共同内容的对话只写个数。
- **神经元图**（`FreeMap.tsx`、`lib/spread.ts`）自己算位置：方框互相推开，有线的互相拉近，最后保证谁也不压着谁。没有随机数，对话和关系不变，图就不变，定时重读时不会跳。实线带箭头，从派出的指向被派出的。没有用 `@maxgraph/core`，因为它得先建一整张自己的图，这里只要几十行。
- **时间线**（`TalkTimeline.tsx`、`lib/timeline.ts`，规则在 `domain/work/times.rs`）：一行一个对话，子代理算在里面；能切换今天、最近 7 天（今天和之前 6 天）和全部。停 10 分钟以上才留空；对话在等的命令和子代理算在工作，后台命令不算。左边的名字不跟着滚动。今天显示时分。打开“全部”时停在最近有活动的一段，其他时段停在“现在”。每行还用文字写着工作了多久、和谁撞车多久，色块的起止时间读屏软件也读得到。
- **撞车的那一段**从两个对话都改过同一个文件（同一个文件夹里）开始，到其中一个一小时没有动静为止，和“正在进行”是同一个一小时；只标在它自己工作的时候。色块更高，不只靠颜色。对话在哪个分支只知道最近的一次，所以按分支算的那种，过去的可能不准。
- 时间线单独用 `GET /board/timeline` 取，只在打开时读，30 秒一次。原来打算从每个对话的“做了什么”里拼，那样要给每个对话各发一次请求。
- 拖动空白处移动，按钮或 `Ctrl+滚轮` 缩放（`logic/sheet.ts`）；触屏直接滑动。
- **图上的虚线**（`MapLines.tsx`、`lib/routes.ts`）是推出来的关系，橙色是撞车。浏览器排好方框之后再量位置画线，方框变了就重新量。线上有一个按钮，点线或按钮都能看到依据，键盘也到得了；按钮会避开方框和别的按钮。关联图的线两头已经说明了原因，所以没有按钮。每个对话最多画三条，留依据最多的；撞车一定画；已经有实线的不再画虚线。全部关系在详情的“有关的对话”里。
- **撞车提醒**在列表、平铺、图和详情里都写成一句话，例如“和‘登录’同时在改 `auth.rs`”，配三角图标，不只靠颜色。
- **这一页分两层**（所有者 2026-12-27 提出）：最上面是并排的数据卡（`features/Fact.tsx`：一个名称、一个大的数字、一行小字，点开看明细），下面是“对话”一整块，标题、总数和说明在左，四种排列的切换在右，垃圾桶和归档在这一块的末尾。不把文字和数据直接放在底板上。
- **最近 7 天的后台命令**是其中一张卡：大字只写用时最多的一类，例如“测试和检查 3 小时 10 分”，其余几类写在下面的小字里，放不下就换行；点开看每一类的明细（`WorkView.week`）。几个对话同时跑的只算一次。一条也没跑完就不显示。
- 每 10 秒重读一次，内容没变就不重画。费用按 API 价格估算，写明用订阅时不会另外收。

### 5.62 在后台做什么（`domain/work/apart.rs`）

后台命令和子代理都不挡着对话往下走。`GET /board/work` 给每个对话写上几个在跑、完成、失败、被停止、不清楚（`beside`），详情里还有后台命令的清单（`jobs`）和每一类用的时间（`took`）。另开的对话不算在内，它自己占一行。

- **分类**（`category.rs`、`programs.rs`）：测试和检查、构建和安装、下载、服务、等待，认不出的是“其他”。看的是命令里的程序和参数，脚本看名字，例如 `scripts/check.sh`。一行里有几类时按这个顺序取第一个，因为时间多半花在它上面。只看程序的位置，所以 `echo cargo test` 不是测试。
- **拆命令**用自己的 `line.rs`，不用 `git_command/shell.rs`：那边决定一条命令能不能执行，遇到 `$`、`*` 或第二条命令就放弃；这里分错了只是图标不对，所以尽量往下读。**不要把 `line.rs` 用在决定能不能执行的地方。**
- **命令显示前先遮住密钥**（`line.rs` 的 `shown`）：名字像密钥的变量和选项的值、网址和 `curl -u` 里的密码、`domain/secrets` 认得出的内容，写在命令里的整个文件也不显示。遮盖在读记录时就做，原文不进接口和日志。它尽量多遮，但不保证遮全。
- **时间**：同一类里同时跑的只算一次，另给各条相加的数，两个数的差就是并行省下的。没有结束时间的不算进去，只写有几条不清楚。
- **等待**：`sleep`、`flock` 这类单独出现时归“等待”。`owo-git-agent queue -- 命令` 按后面的命令归类。一条命令里又等又跑、看不出等了多久时，照主要的类别算，标上 `waits`。
- **被停止**：智能体用工具停掉一条后台命令后，记录里不一定有结束的通知，所以停止成功那一刻就算结束。
- **没有写下结束的，也不会一直“在跑”**（`work/mod.rs` 的 `end_lost`，2026-12-26 用真实记录核对）：
  - 监视（`Monitor`）到时间时，通知里没有状态，只在最后一行写“expired”。认这一行；没有通知时，开始时间加上它自己的时限就是结束。
  - Claude Code 重新启动后，之前的后台命令、监视和子代理都没有了，记录里也不会补写。它给每个开着的对话写了启动时间（`sessions/*.json` 的 `startedAt`），在那之前开始、又没有结束的，算“不清楚”，到重新启动那一刻为止。
  - 做完以后又被叫去做事的子代理，在重新启动之后也不算在做（`scene.rs` 的 `outlived`）。
- **子代理的子代理**归派出它的那个子代理，不归整个对话。结果里写着编号时照编号认，还没有结果时才比较派活的说明。

**Codex 的命令**（`talks/log/codex/`，FR-179；2026-12-27 对照 0.180.0 的源码、别的版本的源码和一份自己试跑的记录）。新版的模型不直接调用工具，而是写一小段 JavaScript，里面再调用 `tools.exec_command`、`tools.apply_patch` 和 `tools.mcp__…`。脚本只说打算做什么；做完的每一件事另有一行 `item_completed`，写着命令、起止时间和退出码。

| Codex 的版本 | 记录里有什么 | 后台的命令 |
| --- | --- | --- |
| 0.176 起 | 做完的命令各有一行；每一步之前写着哪些编号还在跑（`world_state` 的 `command_sessions`） | 在跑时就看得见，结束后知道结果 |
| 0.162 到 0.175 | 做完的命令各有一行 | 结束后才看得见 |
| 更早，用脚本 | 只有脚本；改文件和 MCP 工具有自己的一行 | 不知道，页面照实说（`jobs_unsaid`） |
| 任何版本，不用脚本 | 每次调用和它的回答 | 回答里写着“还在跑，编号是几”，所以知道 |

- **做完的那一行算数，脚本只顶替还没有的**（`items.rs`、`cells.rs`）：脚本在跑时，先显示它一定会执行、还没有结果的第一件事；那一行来了就换成它，不会算两遍。读完以后临时加上的这一条不留在读到一半的状态里。不用脚本时，调用和做完的那一行编号相同，合成一条。
- **读脚本不执行它**（`script.rs`）：只认直接写出来的参数。拼出来的、变量里的、在 `if`、循环、函数或 `&&` 后面的，都不猜。整段读不懂就写“exec”。
- **算不算后台**（`when.rs`）：命令还在跑，而模型已经拿到回答、又能说话了，就算。做完的那一行最多晚 0.2 秒写下，所以差一秒以内不算。因此跑得久、模型一边等一边看的命令也算后台。
- **正在跑的只有编号**（`sessions.rs`）：上一步的脚本里只有一条命令没有结果、又只多了一个编号，才把两者对上；有几条时只写“其他”，结束后才知道是什么。编号不见了、又没有做完的那一行，算“不清楚”。
- **旧版的脚本**：打算执行的命令照样列出来；脚本没有把退出码打印出来的，结果写“不清楚”。同一个对话后来换了新版，从新版的第一条命令起就按新的读。
- **命令的输出**在那一行里最多有 64 KB。只看两样：有没有提交、是不是硬盘满了；看完就丢，不进内存里的记录，也不进日志（5.124）。
- 同一份规则也用在看板的计划（脚本里的 `update_plan`）和重新阅读对话时的工具次数（`talks/transcript/codex.rs`）。
- 钩子不受影响：脚本里调用的工具照样触发钩子，编号和做完的那一行相同，所以 `Live::settle` 仍然对得上。
- **还不知道的**：Codex 被关掉时不写，所以它在后台的命令会显示在跑，到一小时没有动静为止（`STILL_GOING`）；反过来，一小时没有输出任何记录、其实还在跑的，也会写“不清楚”，结束的那一行来了再改对；真的让 Codex 0.180 在后台跑一条命令的记录还没有见过，这一段来自源码和它自己的测试。

**页面**（`features/board/Background.tsx`）：

- 列表里每个对话写一行，例如“后台：2 项在运行 · 1 项失败”；卡片上只写还在运行的个数，因为等的就是它。图标都不动。
- 卡片只问一小时内有动静的对话（`GET /board/work?lately=now`），30 秒一次，离开卡片就停；看“对话”时才读最近 7 天的。
- 详情先写每一类有几条、用了多久，再列每一条。名字用智能体自己写的那句话，没有就写类别。先给 8 条，其余点一下再显示，最多 200 条。命令收着，点开才看。
- 失败用橙色，和任务里的一步相同：智能体通常会换个办法接着做，不等于整件事失败。
- 子代理排成树，写着结果和用时。另开的对话只列名字，它派出的在它自己的详情里。
- 子代理的对话用同一个只读窗口打开。Claude Code 用 `对话:子代理` 定位那个对话文件夹里的记录，Codex 用自己的线程编号。里面提要求的写“派出它的对话”，不写“你”；子代理答完就结束，所以没有“继续”。

### 5.69 标签和服务器的比较（FR-105）

- **一个名称一行**，状态由 `lib/tagSync.ts` 的 `compareTags` 判断：

  | 状态 | 条件 | 颜色 | 能做什么 |
  | --- | --- | --- | --- |
  | 一致 | 两边是同一个标签对象 | 中性 | 删除本机的 |
  | 仅在本机 | 服务器上没有这个名称 | 橙 | 签名、推送、删除 |
  | 仅在服务器 | 本机没有这个名称 | 橙 | 取回 |
  | 两边不一样 | 名称相同，对象不同 | 红 | 比较两个提交、删除本机的 |
  | 没查到 | 有远程，但从来没有得到过回答 | 灰 | 签名、推送、删除 |

  比较的是标签对象，不是提交：本机的签过名、服务器上的没有，也算不一样，并写明是标签本身不同。
- **不等服务器**：列表先显示，`GET /tags/remote` 回答后再标状态。只在打开标签列表、推送标签、远程有变化和点“再查一次”时联网，不定时查。
- **查不到不等于没有**：每次的回答存进 `tags/<项目 id>.json`，连同时间和远程的地址（不含密码）。服务器没有回答时显示上次的结果，写明原因和上次的时间；地址换过，旧的就不算。这时不提供“同步标签”。
- **没有远程**时不比较，也不联网，和以前一样只有本机的标签。
- **和哪个远程比较**一直写在上面。默认是 `origin` 或唯一的那个；有几个远程时能换，选过的按项目记在浏览器的 `owo-tags-remote:<项目 id>`，推送和取回也用它。有几个但都不叫 `origin` 时不猜，先让用户选，选之前不联网。
- **远程变了就重查**：远程的清单每 15 秒和窗口重新获得焦点时读一次（只读本机的设置），名称或地址一变就重新问服务器，终端里改的也算。
- **标签再多也只启动几次 Git**：名称用 `domain/remote_tag.rs` 的 `is_tag_name` 检查，规则和 `git check-ref-format` 相同；取回和查密钥时从标准输入传名称；`git push` 不读标准输入，所以按 16,000 个字符分批，Windows 的命令行放得下。
- **问服务器时不占项目的锁**（`Plan::only_asks`）：取回、清理和推送的演练只问远程，这时照样能提交。
- **一起同步**（`features/TagSync.tsx` 的 `SyncWindow`）：分“要推送的”和“要取回的”两组，一开始什么都不勾，因为标签推送之后就收不回来。先取回，再推送，各走一次演练；没签名的照样先提醒，不同意就停在那里，已经取回的保留。
- **不移动标签**：取回用不带 `--force` 的 `git fetch`，只写所选的 `refs/tags/…`，本机已有的同名标签由 Git 拒绝；推送同样不带 `--force`。想用服务器上的，由用户删除本机的，再取回。取回不改 `FETCH_HEAD`，因为“上次获取”的时间看的是它。

### 5.70 一个提交里的文件夹（FR-106）

- **两种视图，一个部件**：`features/files/ChangedFiles.tsx` 用在历史、“比较”和任务的改动里，“改动”页见 5.100。默认是列表，和以前一样；“文件夹”只显示改过的文件。
- **不另写一份树**：行由 `lib/tree.ts` 的 `buildTree` 和 `visibleRows` 算出，只有一个子文件夹的合成一行。整棵树是 `features/files/ChangedFolders.tsx`，每行的样子和方向键在 `features/files/TreeLine.tsx`，侧边栏的文件树用的也是它。
- **数字**是文件夹里和更下层一共改了几个文件（`countInside`），读屏软件读出完整的说法。改动的种类只写在文件上。
- **收起的文件夹**只记到换提交为止，新选的提交总是全部展开。切换视图时，选中的文件所在的文件夹会展开，所以不会找不到它。之后把那个文件夹收起来，它就显示为选中。
- **选过的视图**存在浏览器的 `owo-files-view`，对所有项目生效；同时显示的几处一起变。
- 文件的右键菜单两种视图相同。文件夹没有右键菜单。

### 5.88 重的活排队做（FR-124）

取舍见 [ADR-0051](adr/0051-line-without-the-service.md)。

```
 owo-git-agent queue -- cargo test
   │ 1. 排进去：queue.json 里加一条，锁住 <编号>.lock
   │ 2. 每半秒看一次：轮到了吗？被取消了吗？
   │ 3. 轮到了：就在这里运行，输入输出直接交给命令
   └ 4. 结束：去掉自己的一条，记下用时
```

- **一个数据文件夹一条队伍**（`<数据文件夹>/queue`）。同一个用户平时只有一条；用 `OWO_GIT_AGENT_HOME` 指到别处就是另一条，两条互相看不见。测试都用临时的文件夹，碰不到真实的。
- **最高的一级“点名要的”命令行不收**：每个智能体都觉得自己最急。只有界面上的“让它先跑”能设。
- **先后**（`domain/queue/order.rs`）：插队的 → 重要程度 → 等满两小时的，等得最久的先 → （已等时间 + 预计用时）÷ 预计用时，大的先 → 先来的。用整数交叉相乘比较，不会有舍入。
- **等满两小时**（`LONG_WAIT`）是给长命令的保底：短的来得比做得完的还快时，它们的比值也在涨，只看比值长的会一直轮不到。（每个对话做完一条才排下一条时用不到它：长的最多等到自己用时的“其他对话数”倍。）它不打断在跑的，也不越过更重要的一级，所以“不急”的仍然可能等很久。插过队的已经在最前面，不再写这个原因。预计时间按同一套规则往后推，会算上“等到那时就满两小时”的。
- **已等时间**只算本来能轮到它的时间（`Ticket::waited`），比值和两小时都用它：
  - 电脑睡眠、改时钟、排队的程序被 Ctrl+Z 停住：不算。排队的程序自己数（`awake.rs`，和下面的“跑满两小时”一样每步最多算 5 秒），和按时钟算的差 30 秒以上才写进队伍，所以平时不多写文件。
  - 暂停队伍：不算，否则暂停一晚上后大家都满两小时，变成先来先做。暂停和继续时由 `Queue::pause` 结清。
  - 等磁盘空间：算，它确实在等，别的先走了。但空间不够时它不能开始，所以那时不排到前面。
- **预计用时**：同一个仓库、同一个子文件夹、同一条命令最近五次通过的中间值；从没通过时取失败里最长的；没有记录按 10 分钟。
- **改队伍**都经过 `Line::change`：锁住 `lock`，读文件，清掉已经不在的，改，有变化才写。文件整个替换，所以只读的人不用锁。
- **还在不在**只看锁，不看心跳。轮到了 15 秒还没来的（例如被 Ctrl+Z 停住）先跳过，回来时位置还在。
- **排队的程序被强行结束，命令还活着**：Linux 和 macOS 上按进程号加启动时间确认，仍占着位置，最多一小时。Linux 读 `/proc`，因为 `ps` 显示的启动时间会差一秒；macOS 用 `ps`。Windows 上直接让出。
- **信号**：终端里的 Ctrl+C 命令自己会收到，排队程序只等它结束。命令启动之前按的，命令收不到，所以启动前后和重跑之前都先看一次有没有收到过信号（`Caller::already`）。其他信号转给命令和它启动的全部程序，8 秒后强行结束。`nohup` 和后台运行时已经关掉的信号不监听，否则等于替命令重新打开。Linux 从 `/proc` 读出关掉了哪些；macOS 的 `ps` 没有这一项，所以启动几个 shell 给自己发信号，看哪个没有结束它（`signals.rs` 的 `survived`）。
- **结束全部子程序**同时按父子关系和进程组找（`tree.rs` 的 `family`）。`(server &)` 的父进程马上就没了，只能靠组。任务的检查有自己的组，全部算；终端里的命令和管道另一边的程序同组，不新建组，因为新的组拿不到输入和 Ctrl+C，所以只算环境里有这个标记的，这一条只有 Linux 做得到。标记里要有文件夹：每条队伍的编号都从 1 开始，只比编号会结束别的队伍的命令。
- **套在里面的不排队**：命令的环境里有 `OWO_GIT_AGENT_QUEUED=<编号>:<队伍的文件夹>`，是这条队伍而且那个编号确实在运行时，里面的 `queue` 直接运行，否则会等自己。
- **跑满两小时让出位置**（`HOLDS`，从开始运行算）：命令接着跑，只是别人不再等它，它要写的空间仍然算着。时间由运行它的程序自己数（`awake.rs`），每步最多算 5 秒，所以睡眠和改时钟都不算。它被 Ctrl+Z 停住时自己数不了，由等着的程序替它数，再记进队伍。结束命令撤不回来，所以只在写了 `--limit` 时才到点结束。
- **同一条命令排了两次不取消旧的**：命令轮到时才读工作树，跑的本来就是最新的提交。前一条结束后，后一条马上看能不能用它的结果（5.89），能用就不等轮到自己。
- **不留什么**：命令只存遮过密钥、最多 200 个字符的一行（`domain/queue/shown.rs`）。整段的脚本和带空格的词只写成 `…`，因为没有规则能认出里面所有的密码；`--name` 给它起名字；记录里只有摘要，用 `queue/key` 计算。输出和环境变量不记，日志里也没有命令。
- **退出码**照 `timeout` 的惯例：124 超时，125 没有运行或被取消，126 不能运行，127 找不到。被信号结束的是 128 加编号。
- **同时跑几个**（`order.rs` 的 `places`）：想要几个由用户定，默认 1；每个至少要 4 个处理器核心和 8 GB 空闲内存。只有 Linux 能读到空闲内存，别的系统只看核心。

**从本程序开的任务**：

- **任务后的检查**（`workspace/tasks/check.rs`）由服务自己排队和运行，最多 30 分钟，从轮到时算起。已经通过的不重做；空间不够、被中断不退回给智能体，因为它改代码也没用。检查一定是检查，所以命令看不出种类时也按检查算。
- **智能体自己运行的命令**还要自己加前缀，技能包里写了。要不要像 `git` 那样替它们拦下来，还没定，见[方案](plans/2026-12-25-queue.md#定下来的事)。

**界面**（`features/queue`，两套共用）：

- 侧边栏下面的一行只在有东西在跑、在等或队伍暂停时出现，写“1 个在跑，3 个在等”。经典界面收成窄条时只留图标。它每 5 秒看一次，数目没变就不重画。
- 窗口里先是在跑的，再按开始的先后列出等着的，每 2 秒更新。停止在跑的要先确认，因为做了的会白费；取消等着的不用。跑满两小时的标成橙色，由用户决定要不要停。
- 插队把重要程度设成“点名要的”（`Queue::jump`），这是设它的唯一办法。几条都插过队时，最后点的在前面。
- 接口（`/queue`）只能看和调整，给的都是时间长度，不是时刻。取消只是做记号，由排队的那个程序自己结束命令。
- 任务的检查还没轮到时，任务里的标签写“在等”，并写明前面几个、大约等多久。这来自队伍，不存进任务：给 `Step` 加取值，0.1.0 就读不了。

### 5.89 排队的命令：结果和空间（FR-125）

**命令是做什么的**（`kind.rs`）从文字看出来，分四种，拿不准就算“别的”：

| 种类 | 例子 | 排队 | 通过过就跳过 | 出意外时重跑 |
| --- | --- | --- | --- | --- |
| 轻的 | `cargo check`、`tsc`、`npm run lint` | 不排；预计要一分钟以上时照样排 | 要写 `--reuse` | 会 |
| 检查 | `cargo test`、`npm test`、`scripts/check.sh`，选项都认识 | 排 | 会 | 会 |
| 构建 | `cargo build`、`npm run build` | 排 | 要写 `--reuse`：成品可能已经删了 | 会 |
| 别的 | `scripts/release.sh`、`bash -c '…'` | 排 | 要写 `--reuse` | 不会：跑两次可能出事 |

**直接用上次的结果**：同一条命令最近一次有结果的运行是“通过”，在一天之内，而且“状态”相同。状态是一个摘要，由提交、程序文件的位置和修改时间、编译器的版本（`tools.rs`）、环境变量算出；工作树有没提交的改动（包括没跟踪的文件）时没有状态，也就不能用。运行前后各算一次，不一样就不记。排队之前看一次，轮到时再看一次，所以两个对话等同一条检查时只跑一次。

- **几个工作树共用一个编译目录**（`builds.rs`）：Cargo 只比文件时间，不看来自哪个文件夹，所以会直接跑另一个工作树的代码，还显示通过。运行前用 `cargo metadata` 问出编译目录（变量、`--target-dir` 和设置文件都算），不是这个工作树专用的就记进 `queue/builds.json`。同一个仓库有两个工作树用过时提醒一句，这次的结果不留着用；目录删掉以后重新算。只看得到经过队伍的命令。
- **编译器的版本**：`rustup update` 以后 `cargo` 的位置不变，所以要问 `rustc -vV`、`node --version` 这些。按命令和项目里的文件（例如 `Cargo.toml`）决定问哪几个，问不出来就没有状态。
- **选项**：检查带了 `options.rs` 里没有的选项就当成构建，一律重跑，因为可能要写报告，或者有人要看输出。
- **被中断过的不算**，即使退出码是 0：脚本收到信号后可能收拾好再正常退出。
- 不影响结果的环境变量（终端、会话编号等）列在 `surroundings.rs`；不认识的都算有影响，最多多跑一次。
- 不看被 Git 忽略的文件和 `PATH` 里的其他工具，所以只保留一天，并且有 `--again`。
- 同一个仓库的不同工作树可以互相用。

**空间**（`room.rs`）看两处：临时文件夹和项目。需要多少，取最近五次写入量的中间值加 0.5 GB；没有记录按 1 GB；上一次是空间满了，就取那次的两倍。估计的都不超过整块盘（或限额）的一半，否则一次写得多就再也跑不了，小的磁盘也跑不了新的命令。写入量由运行时每半秒看一次剩余空间得出，别人同时在写时会偏大，所以取中间值。正在跑的别的命令要用的也算进去。

- Linux 的 `/tmp` 常在内存里，而且每个用户只能用其中的 80 %（systemd 的默认值，挂载选项里有 `usrquota`），`df` 看不出来。先当作里面的都是自己的来算；这样不够时才把自己的文件加一遍，三十多万个文件约 1.3 秒。
- 不够时先清缓存（`caches.rs`）：只删 Cargo 的 `incremental`，只在这个工作树自己的文件夹里（在工作树之内，或名字是 Cargo 按路径算出的 `a1/ecd0ae38a79266`），要有 `CACHEDIR.TAG`，并且能拿到 Cargo 的锁，也就是没人在构建。链接不跟。
- 还不够就退回队伍，别的先跑；每 20 秒再看一次，最多 30 分钟；没有别的在跑时只等 2 分钟，因为没有谁会腾出地方。等完以后，估计的照样跑，`--space` 写明的不跑，剩不到 100 MB 时都不跑，退出码 125。

**结果**：命令以非零结束时，如果期间空间不到 100 MB，算“空间满了”；退出码是 129、130、137、143 算“被中断”，其他信号（例如 139）是程序自己崩溃，算没通过。这两种和超时都不算代码的问题，会写明并重排一次。空间满的那一刻短于半秒时看不出来，会算成没通过。

### 5.79 看 GitHub 的分支规则（FR-115）

取舍见 [ADR-0046](adr/0046-two-kinds-of-branch-rules.md)。这一节只读；新建和修改见 5.81 和 5.82。

- **两套一起看**：规则集（`github/rulesets.rs`）和旧的分支保护（`github/classic.rs`）同时生效，读进来以后都写成 `domain/branch_rules` 的 `Demand`，后面的判断和界面只有一份。
- **打开一个分支的规则要发的请求**：生效的规则、规则集的清单、分支本身、一次 GraphQL，再加每个生效的规则集一次（名称，以及这个账号能不能例外）。每一页 100 条，最多 10 页。
- **受保护的分支**只问一次 `GET /branches?protected=true`，不逐个分支问。
- **不认识的规则保留原名**，认识的规则里有不认识的选项时写“还有别的选项”。
- **旧保护看得到多少**（`Sight`）：没有、全部、只有一部分、看不到。最后一种是 GitHub 说分支受保护，却没有给出任何规则；这时写明看不到，不写“没有保护”。
- **这个账号能不能例外**（`Exception`）：规则集由 GitHub 直接说；旧保护默认不管管理员，由 `older.rs` 推出来。GitHub 的文档没有写清楚管理员能不能强推和删除，所以这两条记为“不知道”。不是管理员的，只要旧保护没有写明不许任何人绕过，也记为“不知道”：GitHub 给的那一部分（`refUpdateRule`）有没有去掉例外名单里的人，文档没有写。
- **还不存在的分支**：规则集照样能查；旧保护要读出全部规则，按名称比较（`name_pattern.rs`，和 GitHub 一样用 `fnmatch`，`*` 不跨 `/`）。写着完整名称的优先，其次是最早建立的，只有一条生效。不是管理员的看不到这份清单，记为只查到一部分。
- 主分支没有保护时，只说谁都能强推；GitHub 不让任何人删除默认分支。
- **套餐不支持**时返回 `branch_rules_plan`。GitHub 用 403 和一句英文说明，按原文识别；换了说法就显示为一般的“没有权限”。
- **界面**：GitHub 页的“分支保护”。左边是分支，默认主分支，受保护的带盾牌；右边每个规则集一张卡片，旧保护单独一张，停用的放在最后。分支列表的右键菜单里有“GitHub 上的保护”，直接打开那个分支（`logic/branchRules.ts` 的 `showRules`）。每条规则的说法只写在 `lib/ruleWords.ts`。
- **每个“去网页”都是能点开的链接**：管理员打开的是能修改的那一页；没有权限的人写明要由谁来改，只给看得到的页面。旧保护的设置页只有管理员能打开，所以不给别人。
- 分支列表里的标记按实际推送到的分支算：本机的 `main` 跟着 `origin/main`，两个都带。没查到时写一句话，不让没有标记看起来像没有保护；没登录、不在 GitHub 上或套餐不支持时不写。
- 规则的内容和分支名来自 GitHub，只当文字显示，不写进日志。网页地址以 `https://github.com/` 开头才会变成链接。

### 5.80 推送和合并前先说会不会被 GitHub 挡住（FR-116）

取舍见 [ADR-0048](adr/0048-say-before-a-push-what-github-will-stop.md)。规则从 5.79 来，判断在 `domain/branch_rules/ahead.rs`，没有 IO。

- **三种说法**：会被挡住（本机就能确定）、可能被挡住（要看 GitHub）、规则不允许但你可以例外。都不相关时什么也不写。

  | 规则 | 会被挡住 | 可能被挡住 |
  | --- | --- | --- |
  | 不能强制推送 | 会丢掉那边已有的提交 | |
  | 不能删除、不能新建 | 正在删除、新建 | |
  | 不能有合并提交 | 新的提交里有合并提交 | |
  | 要签名 | 有提交没签名 | 都签了，但 GitHub 不一定认 |
  | 要拉取请求 | 直接推送，除非提交已经在批准过的里面 | 新建分支时 |
  | 检查、部署、扫描、文件大小等 | | 都是 |
  | 不认识的 | | 都是 |

- **例外**：规则集里“总是例外”的才放行；只在合并 PR 时例外的，推送仍按会被挡住算；不知道的，最多说可能。
- **推去哪里由 Git 说**：读 `git push --dry-run --porcelain` 的输出（`domain/pushed.rs`），里面有每个地址、每个分支，以及分支是不是新的、原来在哪。`push.default`、`remote.pushDefault`、`pushRemote`、`insteadOf`、几个推送地址，都不用自己算。关掉预演时也这样试一次，只是不显示画面。一次最多查 10 个分支的规则，再多的写“没查到”。
- **这次推送带来什么**（`git/arrival.rs`）：从服务器上原来的位置数起。那个提交本机没有时，数出来的可能偏多，所以合并提交和没签名的提交只说“可能”。没签名的最多查最新 500 个提交，查不完时按“可能”算。
- **标签**：GitHub 不提供“哪些规则管这个标签”，所以只列出生效的标签规则集，写明没有核对（`github/tag_rules.rs`）。
- **最多等 4 秒**，和“仓库是否公开”同时问，几个地址合起来也是 4 秒。先问 Git，Git 拒绝时不再问 GitHub。没查到、只查到一部分、全部查到，分别是 `Told` 的三个值；只有一部分时照实写明。
- **本机合并**：`GET /integrate/rules` 单独问，不拖慢合并的预演；超过半秒显示“正在查”，失败时写没查到。这里不联系服务器，推去哪里问 `git for-each-ref` 的 `%(push)`，分支在不在问 GitHub。merge 按多一个合并提交算；rebase 改写了那边已有的提交时，之后要强制推送。
- **PR 不能合并时**（`rules_of_pull`）：GitHub 已经说被挡住，所以只写这个 PR 还缺什么（`Demand::Reviews`）：还差几个人批准、有人要求修改、哪些检查没通过。批准只数有写权限的人（`latestOpinionatedReviews`）。人数够了还没通过时，说可能还差负责文件的人或另一个人的批准，因为没有读是谁批准的。规则里的检查名不带工作流的名称，用 `Check.context` 比较。
- **界面**：`ForecastView` 用 `Obstacles` 按三种说法分组，同一个规则集的几条放在一起，名称就是去 GitHub 的链接；打不开设置页的账号，旧保护只显示名称。需要 PR 时多一个“新建分支”（`Question.detour`），它从当前的提交开始。推送按钮一直能点。合并的预演里，merge 和 rebase 结果不同才写在各自的卡片里，相同就在下面写一次（`laterPush`）。
- **没查到只说一次**：公开还是私有也没查到时，两件事合成一句。
- **真的被拒绝后**（`domain/failure.rs` 的 `refused_by_github`）：`GH006`、`GH013` 变成 `git_push_rules`，只留下 GitHub 写的原因；`GH013` 里提到推送保护的是 `git_push_secrets`。

### 5.81 新建分支保护（FR-117）

取舍和在真的 GitHub 上试出来的结果见 [ADR-0047](adr/0047-change-rulesets-in-their-own-text.md)。只做规则集，不新建旧的分支保护。

```
 选要求 ─► 重新读 GitHub ─► 现在 / 改后 + 提醒 ─► 同意 ─► 再读一次 ─► 发送一次 ─► 再读，核对
                                                         └ 不一样：停下，显示新的比较
```

- **能选的要求**（`Wish`）：不能强推、不能删除、要通过 PR、几个人批准、讨论都解决、要通过的检查、要签名、不要合并提交。推荐设置只有前两项，日常习惯不变。
- **名称**自动起一个没用过的。新的规则集写明分支的完整名称（`refs/heads/main`），只管这一个分支。
- **检查的名称**从最近运行过的里勾选：分支上最新的提交，加最近更新的 5 个 PR，检查和状态都算。也能自己填；没运行过的在比较里提醒，因为打错一个字就谁都合并不了。没查到时写明，不当作“没有”。
- **比较**（`lib/ruleTable.ts`）把对这个分支生效的**全部**规则合起来，以最严的为准，用“可以、不可以、2 个人”这样的话，不出现 GitHub 的规则名。强推、删除、直接推送总是写出来，其余的有一边要求才写。变了的一格用粗体，前面有一个箭头（读屏软件念“改了”），没变的一行用次要文字色。不用蓝色：蓝色只表示能点。
- **写明管谁**：默认也包括管理员自己；打开“仓库管理员可以例外”时写明管理员除外。规则集还管别的分支时，列出是哪些。
- **先提醒**（`Warning`）：能推送的人不够批准的人数（自己不能批准自己的）；要求签名而项目没打开签名；要通过的检查最近没运行过；仓库是私有的，免费套餐可能不生效。只提醒，不拦。已经是这样的不再提醒。
- **只发送一次，内容和预览一致**。退出和“返回”都不发送任何东西；返回以后填过的还在。
- 发送以后最多看三次它有没有对这个分支生效；没有就写明“已保存，但 GitHub 没有让它生效”。

### 5.82 修改、停用和删除规则集（FR-118）

- **在读到的原文上改**（`github/ruleset_body.rs` 的 `change`）：只改动过的几项，不认识的规则和选项一字不差。只发送改过的顶层项；停用和启用只发 `enforcement`。
- **这里不能改的规则**列出来，写明保持不变；例外名单里除管理员以外的只写有几个。
- **别人刚改过**：`seen` 是原文和生效规则的摘要，保存前重新算。不一样返回 `branch_rules_changed`，什么也不写，窗口里换成新的比较。
- **不让保存的三种**：读不到例外名单（`branch_rules_no_right`）、数目和 GraphQL 对不上（`branch_rules_incomplete`）、属于组织或企业（`branch_rules_elsewhere`）。都给网页的链接。没有管理权限的账号看不到这些按钮。
- **修改时至少留一条规则**，保持不变的也算。全部去掉等于取消保护，要走停用或删除，那里会先问。
- **停用和删除分开**。两个确认框都先显示比较；删除的焦点停在“取消”，并建议改用停用。
- **原文先存在本机**（`workspace/kept_rules.rs`），再发送。改过的能“恢复成之前的内容”，删掉的列在页面最下面，能重新建立；GitHub 会给新的编号。重新建立成功后，这份记录就删掉。
- **断线**：不重发，先问一次 GitHub 到底收到了没有。收到了就照常往下走；没收到或者问不到就显示错误，原文留着。还在 GitHub 上的规则集不会列进“在这里删除的”。

### 5.83 旧的分支保护的出路（FR-119）

- 旧保护不在这里改（ADR-0046）。旁边写明转成规则集后就能在这里改，链接打开仓库的分支设置页；转换由 GitHub 做，没有找到接口。
- 旧保护和规则集都有的要求（`branch_rules/overlap.rs`）写在旧保护的卡片上：删掉旧的，这几条也不会变。只算对所有人都生效的规则集；有例外的不算，因为删掉旧的会让那些人绕过去。只提示，不代替用户删。

### 5.64 接管没有 Git 的文件夹（FR-100）

```
 设置、添加项目、拖进窗口 ─► 检查文件夹 ─► 说明会发生什么 ─► git init ─► 建议忽略 ─► 列出文件 ─► 查密钥 ─► 提交
                               │ 有障碍                      （同意后）    （可以跳过）
                               ▼
                       说明原因，能添加现有仓库时给按钮
```

- **检查**（`workspace/takeover.rs` 的 `obstacle`）按顺序看：整个磁盘、个人文件夹或包含它的文件夹；Git 自己存数据的文件夹；已经是仓库；在另一个仓库里面；有 `.git` 但 Git 读不懂；里面 12 层以内已经有仓库；不能写入。每一种都有自己的错误码 `takeover_…`，执行前再查一遍。
- 外层仓库明确忽略了这个文件夹时不算障碍：有人用一个仓库保存整个个人文件夹的设置。
- **能不能写入是试出来的**：建一个 `.owo-` 开头的空文件夹，马上删掉。只看权限位会判断错，尤其在 Windows 上。
- `git init` 带上 `--initial-branch`，名称先由 Git 检查。建议的名称来自 `init.defaultBranch`，没有时用 `main`。加进列表失败时，把刚建的 `.git` 收回。
- **不自动提交**，也不预先暂存。第一次提交走平时的路：`/stage`、`logic/secrets.ts` 的检查、`/commits`。取消检查时文件留在暂存区。
- **建议忽略什么**（`domain/takeover.rs`）：依赖、生成的内容、可能有密码的文件、超过 50 MB 的文件、系统留下的文件。`build`、`target`、`dist` 这类常见的名字，要旁边有对应的工具文件才算，免得把用户自己的文件夹忽略掉。已有的规则不重复。写入用 5.50 的 `PUT /ignore`，不另写一份。
- 里面有自己仓库的文件夹（接管之后才放进来的）不会一起提交，单独列出。
- 窗口不放在 `Tool` 里：密钥检查自己就是一个 `Tool`，会把它换掉。`TakeoverProvider` 让两个窗口叠着显示。
- 关掉窗口以后，只要还没有提交过，“改动”页上方一直有“准备第一次提交”。
- **恢复原样**：从列表移除，再删掉 `.git`。程序只说明步骤和路径，不代删：里面可能已经有用户的历史。

### 5.65 其他工作目录（FR-101）

快速切换按名称、路径和分支查找项目、工作目录和可打开的子模块，游离时显示短编号。文件树把子模块列为可搜索的独立路径，未下载的可以进入管理页。

一个仓库可以同时在几个文件夹里打开，每个文件夹一个分支，Git 叫它 worktree。它们共用历史、分支、收起的改动和设置，只有打开的文件和暂存区是自己的。

- **不是另一个项目**（[ADR-0037](adr/0037-further-folders-belong-to-their-project.md)）：它们不写进 `projects.json`，每次从 Git 的记录里读出来（`workspace/trees`）。编号和项目一样由路径算出，所以所有 `/projects/{id}` 的接口都能直接用。侧边栏把它们列在所属项目的下面，只在打开着这个项目时显示，最多 5 个。
- **两种编号**：`Workspace::repo(id)` 是打开的那个文件夹，用来运行 Git；`Workspace::project(id)` 是它所属的项目，看板、任务、对话、AI 许可、不是密钥的标记、历史里的密钥和用量都按它存。在工作目录里改这些设置，改的是项目。看板的入口（`board/`、`papers.rs`、`lists/`、`work.rs`）一开始就换成项目的编号，所以它读写的待办文件和它的锁也是项目的；从看板跳到一个提交时，打开的是当前文件夹的历史。
- 用户自己把工作目录加进过项目列表的，仍然是单独的项目，也不能在这里删除。
- **锁按仓库，不按文件夹**（`workspace/locks.rs`）：几个文件夹共用一份历史，两边同时提交会互相妨碍。锁的名称是 Git 存历史的那个文件夹。访问远程的锁也一样，并且仍然和改动的锁分开。
- **任务建的由任务管理**：只要任务的记录还在并且没有结束，就不能在这里删除、锁定或清理；记录读不出来也算。没有记录的是残留，可以删。
- **放在哪**：建议放在主文件夹旁边，名称是“项目-分支”。放在一个仓库里面会被当成要提交的内容，所以拒绝，除非那个仓库忽略了这个位置。建不成时不留下新分支。
- **分支只能在一个文件夹里打开**，这是 Git 的规则。分支列表写明它在哪，“切换”换成“去那个文件夹”。那个文件夹已经不在时照实说，按钮换成“管理工作目录”，在那里清理记录。
- **删除之前**先列出会丢什么（`Farewell`），默认停在“取消”。没提交的改动和不在任何分支里的提交存进备份，在主文件夹里也能恢复；忽略的文件、只在子模块里有的内容（5.67）和里面的其他仓库找不回来，所以逐个列出。不在分支里的提交最多列 50 个，还有更多就写明。Git 把里面的其他仓库当成一个新文件，备份里只会有它的编号，所以不能算进“没提交的改动”。里面还有同一个项目的另一个工作目录时不能删，要先删里面那个。列出之后又变了，就重新列一次再问：`seen` 除了仓库的状态，还算进忽略的文件、里面的仓库和子模块的状态。里面开着终端时先要关掉。删除的命令从主文件夹运行。
- **清理记录也会丢东西**：文件夹不在了，它的子模块的历史还在 Git 的记录里（`.git/worktrees/<名称>/modules`），会跟着记录一起删掉。所以先查（`before_forgetting`），有别处没有的内容就列出来再问；没带着看过的 `seen` 来清理，全部不动。文件夹还在、只是丢了 `.git` 文件时，Git 不肯清理，程序只删这一条记录，文件夹里的文件不动。锁定的、又回来的和属于任务的跳过，不影响其他的。不用 `git worktree prune`：它会把没插上的硬盘里的也一起清掉。
- **子模块当项目打开时**，Git 把存历史的地方报成主文件夹。`Git::checkouts` 按 `core.worktree` 换回真正的文件夹。
- 新的工作目录里没有忽略的文件。项目装了通用技能包时，像任务的文件夹一样再放一次链接。
- 大小一个一个统计，不同时读，免得硬盘忙不过来。

### 5.66 子模块（FR-102）

子模块是放在项目里的另一个仓库，项目只记录它该停在哪个提交。为什么由程序来问、不跟着 Git 的设置自动走，见 [ADR-0038](adr/0038-submodules-are-asked-about.md)。

- **`.gitmodules` 不可信**：克隆谁的项目，就由谁来写。地址只放行 `https`、`ssh`、`http`、`git`，先把 `../lib.git` 这样的相对地址按主项目的远程换算完整再检查（`domain/submodule/address.rs`）。会启动程序的（`ext::…`）、本机路径、不完整的、名称或路径里有控制字符或 `..` 的一律不下载，写明原因。命令还带上 `GIT_ALLOW_PROTOCOL`，Git 自己再拦一次。
  - 地址只在一处拆开（`domain/address.rs`）：界面显示的、用来比较的和交给 Git 的都从那里来。拆出来的服务器不是谁都看成同一个的，就不用这个地址。认 GitHub 仓库、隐藏密码也走这里。
- **联系谁，先让用户看到**：显示的是 `insteadOf` 改写之后的地址，因为真正联系的是它；和 `.gitmodules` 里写的不同时两个都写。不在主项目自己的服务器上的、没有加密的各有一个标签。地址里的密码不显示，也不进日志。
- **地址变了要重新同意**：`.git/config` 里的地址就是用户同意过的。`.gitmodules` 换了地址，就把新旧都列出来；没同意之前继续用旧的。界面把看到的提交和地址一起发回来（`Wanted`），服务拿到锁以后重新读一次，任何一项不同就返回 `git_state_changed`，全部不动。
- **更新的命令固定带 `--checkout`**：否则 `.git/config` 里的 `submodule.<名称>.update = !命令` 会被运行。不用 `--force`、`--recursive` 和 `submodule foreach`。里面还有子模块时只说有几个，不下载。
- **不丢东西**：里面有没提交的改动，或者合并、变基没做完，就不更新，写明是哪几个文件。停着的提交不在任何分支里时，先在子模块自己的备份里存一份。一个失败不影响其他的。
- **移除又撤销的、`deinit` 过的能回来**：Git 的设置里没有它的条目，`git submodule update` 会跳过它，还返回成功。所以更新前补上条目（`Git::take_up`），地址用它自己历史里的那个，不联网。文件夹不在时，Git 连历史都不肯读，用 `Git::of_history` 打开。
- **两把锁**：先主项目，再子模块（`lock_changes_in`、`lock_remote_in`）。联网时不占着改动的锁，拿回锁以后再核对一次。
- **提醒**：状态里只有一个 `submodules`，说明项目里有没有 `.gitmodules`，不启动 Git。完整的列表在打开项目、`HEAD` 变了、或者改动里子模块那部分变了时读一次；提醒条显示着的时候每 15 秒读一次，因为用户可能在终端里更新。“先不用”只管到下次变化。停在更新的提交、并且在分支上的，当作有人正在里面工作，不提醒。
- **不会误退**：拉取以后子模块还停在旧提交，看起来像用户的改动，“全部暂存”再提交就把别人的更新退回去了。所以提交前比较暂存的提交和 `HEAD` 里记录的（`turn.rs`）：更旧、分叉、或者本机没有那个提交而比不出来的，都要用户同意，同意的编号放进 `accepted`。合并时和对方分支一致的不问。这里直接比较两个提交，不看状态，所以 `ignore = all` 也藏不住。
- **放弃子模块的改动**，等于回到记录的提交，走同一个窗口。只有里面的文件变了时，主项目没有东西可以暂存，所以不给暂存的按钮，并说明要在子模块里提交。
- **自己的命令一律关掉 `submodule.recurse`**（`Git::command`），只有获取除外：它不改文件，只联系同意过的地址。否则放弃改动、切换分支和 `reset --hard` 会丢掉子模块里的改动，预演里却没有。差异固定用 `diff.submodule=short`，别的格式读不懂。
- 需要 Git 2.45.1：2.45.0 在大小写不敏感的硬盘上有漏洞（CVE-2024-32002），只有它不给下载。

### 5.67 子模块变了什么（FR-103）

项目里只记着子模块的提交编号，Git 的差异也只有两行编号。这里把编号换成看得懂的话。

- **差异**：`FileDiff.submodule` 是 `{ path, from, to }`，从 Git 的文件头（模式 `160000`）认出来，不看内容，因为普通文件也能写着 `Subproject commit …`。界面用 `features/submodules/StepView.tsx` 的 `Difference` 或 `FileContent`，它们遇到子模块就改成列出提交。两个编号相同，说明只有里面的文件变了。
- **中间的提交**由 `submodule_walk` 从子模块里读，两边各最多 50 个，不联网。子模块没下载，或者本机没有其中一个提交，就说列不出来，不猜。任务先看自己的文件夹，再看项目；子模块常常只在主文件夹里下载过。
- **预演**：副本里的子模块是空的，Git 不会说它变了，所以自己比较前后记录的提交（`moved_submodules`），放进 `Rehearsal.submodules`。它们不算进“文件夹里会变的文件”，因为 Git 不动子模块的文件夹；下载过的，之后会出现在没暂存的改动里，图里也这样画。合并的预览里，两边都改过的那个不写：Git 到时候才决定结果。
- **没推送的提交**（`Rehearsal.unpushed`）：把要推送的提交里用到的子模块提交，和子模块已知的远程分支比较，不联网。中途用过、后来又换掉的也算，因为别人下载历史时同样需要。用户关掉推送的演练时，这个提醒照样给；智能体的 `git push` 也有。只提醒，不拦：远程分支的记录可能是旧的。
- **随文件夹一起丢掉的内容**（`submodule_losses`）：worktree 里子模块的历史存在它自己的 `modules/` 里，删除文件夹时一起删掉。算进去的有没推送的提交（本地分支、标签、储藏和当前 HEAD 能找到的提交，扣除已知远程分支和原有记录中的提交）、没提交的文件、程序给它做的备份（`refs/owo-backup`，只算服务器上没有的）和忽略的文件（列出名称，最多 20 个）。子模块的文件夹已经删了、历史还在的，也查。确认后标签有变，即使提交数相同也要重新确认。
  - 任务的采用：停下，请用户先在里面推送，不能跳过，否则分支会指着一个谁也没有的提交。只剩忽略的文件时例外：它们没法推送，所以列出来问一次，同意就继续。撤回和删除工作目录：列出来，同意后才删。同意的是看过的那个状态（`Loss.state`），后来又提交、改写提交或多了文件，就重新问。

### 5.68 增减和打开子模块（FR-104）

四件事都会改 `.gitmodules` 或记录的提交，做完停在“已暂存”，由用户提交。`.gitmodules` 里有没暂存的改动时先停下（`submodule_file_changed`）：Git 只能整个文件一起暂存，会把用户的改动悄悄带上。

- **先看地址，再联网**：输入时就换算出最后会联系的地址（`offer_address`），规则和 5.66 一样，不联网。开始时把看到的地址发回来，对不上就返回 `git_state_changed`。带密码或令牌的地址不收，因为它会写进项目，谁都看得到；也因此这个接口用 `POST`，地址不进请求的网址。
- **添加**分成两段，不直接用 `git submodule add <地址>`：它联网的时候一直占着暂存区，失败以后还会留下一半。
  - 先 `git clone` 到那个文件夹，只占联网的锁；再拿改动的锁，用 `submodule add --name` 登记这个现成的仓库，并用 `absorbgitdirs` 把历史移到 `.git/modules`。
  - 文件夹必须是空的或者不存在，Git 不认识它，也不忽略它，中间不能经过符号链接。失败就把刚下载的删掉，什么都不留。
  - 名称和文件夹一样。`.git/modules` 里已经有同名的历史时加上 `-2`：那是移除过的，可能是另一个仓库。
  - 空仓库没有提交可以记录，所以不能加。`--branch` 也接受标签名，所以下载后再核对一次停在哪个分支。
- **移除**：先列出会失去什么（`Parting`），默认停在“取消”。没提交的改动和不在分支里的提交先进子模块自己的备份；忽略的文件找不回来，列出名字。历史留在 `.git/modules`，撤销移除以后不联网就能恢复。文件夹里还有别的仓库，或者里层的子模块有没提交的内容时不给移除，因为哪个备份都没有它们。
  - `git rm` 会漏掉名称里带 `[1]` 这类符号的条目，所以 `.gitmodules` 和 `.git/config` 里的那一段由程序自己再删一次。最后一个也移除了，就连空的 `.gitmodules` 一起删。
- **改地址**：新旧并排显示，写进 `.gitmodules`。不联网，停在哪个提交也不变。已经下载过的，自己这边马上换用新地址，因为用户刚刚同意过；别人会按 5.66 重新问。
- **换到最新的**：先写明会联系谁，用户点了才获取，然后列出多了和少了哪些提交，再同意一次才切过去。看哪个分支由 `.gitmodules` 的 `branch` 决定，`.` 表示和主项目同名，没写就问服务器的默认分支。
  - 切过去以后马上把新提交暂存（`update-index --cacheinfo`，`ignore = all` 也挡不住）。不暂存的话，提醒条会说它和记录的不一致，劝用户退回去。
  - 里面有没提交的改动、或者地址有变化还没同意时，不显示这个按钮。
- **当成项目打开**（`workspace/submodules/open.rs`，理由见 ADR-0039）：点“打开”就加进项目列表，历史、分支、看板、提交和推送都和普通项目一样。不自动出现，从列表移除也不删文件。
  - AI 能不能读，单独问：新项目的许可总是“问我”，不沿用主项目的。主项目自己的文件列表里也没有子模块的文件，所以在主项目里问 AI 读不到它们。
  - “属于哪个项目”不存，每次读列表时算（`Workspace::parts`）：子模块的历史放在外层那个文件夹的 Git 存储里（`modules`），看 `.git` 文件指向哪里就知道，只读几个小文件。只是碰巧放在项目里面的别的仓库不算。隔了一层没加进列表的，算到再外面那一个。放在其他工作目录里的子模块，算到那个项目。
  - 侧边栏里排在主项目正下方，往里缩一点，写着“属于 …”。分组和置顶都跟着主项目，所以设置和右键菜单里没有这两项。搜索时主项目不在结果里，它就单独显示。
  - 还在列表里的子模块，不能从主项目里移除，它所在的工作目录也不能删除（`tree_listed`）：没有人会想到，在一个项目里点移除，另一个项目的文件夹就没了。
  - 入口有四个：子模块列表、“里面的文件改了”的说明、冲突，以及推送前的提醒。最后一个会先关掉推送的询问，什么都不推送。

### 5.71 本地模型、失败的请求和智能体的付费方式（FR-107）

**本地模型**

- 在“用量”里单独一组，写明请求次数、token、用时和速度。没有用过时写“还没有用过”。
- 每个请求记下总用时（`time`）和从第一个字到结束的时间（`writing`），单位是毫秒。速度等于收到的 token 除以 `writing`：读题的快慢取决于问题多长，算进去就没法比较。模型的思考算在内，因为它也是逐字写出来的。
- `writing` 不到 50 毫秒的不算速度：那是服务一次交出了整段回答。
- 旧记录没有这两个时间，写“没有记下用时”。只有一部分记了的，写明是其中几次的（`timed`），不把几秒说成是几百次的用时。

**失败的请求**

- 记下错误码（`failed`），按提供商、模型和原因合计，显示时用错误码自己的译文。用户自己停止的不是失败。
- 只有连不上和被拒绝（4xx）的算没有到达模型（`reached` 为假），不进任何合计。等太久、连接中断和服务器出错（5xx）时，模型可能已经在工作，所以算进次数，没有 token 数的费用是未知（`ai/http.rs` 的 `Failed`）。
- 智能体没有成功的请求不计数，因为两边都不单独说明。界面上写明了。

**智能体的付费方式**（2026-12-25 核对两边的官方文档和 Codex 0.169.0 的源码）

| | 订阅 | API 密钥 | 未知 |
| --- | --- | --- | --- |
| Claude Code | 第一条消息的 `apiKeySource` 是 `none`，并且 `claude auth status` 的 `authMethod` 是 `claude.ai` | `apiKeySource` 是 `ANTHROPIC_API_KEY`、`apiKeyHelper` 或 `/login managed key` | 其他值；令牌登录；请求发给别的地址或云平台；这一轮里从订阅换成了 credits（见 5.102） |
| Codex | `account/read` 的 `type` 是 `chatgpt` | `type` 是 `apiKey` | 其他值；`modelProvider` 不是 `openai`；设置了 `openai_base_url`；`planType` 是按用量收费的（含 `usage_based` 或 `consumption`）或 `unknown` |

- **订阅**的费用记 0，**密钥**的记估算的费用，**未知**的费用也是未知，绝不当作免费。旧版本的记录没有付费方式，所以是未知。
- Claude Code 的费用用它自己给的 `costUSD`：一轮里有很多请求，只有它知道每个请求有多长、该按哪一档收费。它说不认识价格（`costBasis` 为 `unknown`）时是未知。
- Codex 不给费用，按官方价格表算。快速通道等另有价格，子智能体用的模型不清楚，这两种都是未知。
- **Claude Code 没给结果就结束的一轮**（断网、程序退出、停止后没反应）：它只在一轮结束时说用了多少，所以补记一条，没有 token 数。用密钥或分不清时费用未知，总额因此写“至少”；用订阅的仍是 0。
- 问不出付费方式不影响任务。Claude Code 的登录方式和任务同时查询，一轮结束时最多再等 5 秒。

已知的限制：

- 订阅用完、改由 credits 付的那一段，见 5.102。
- 退回 0.1.0 后，旧版本不认识 `reached`，会把没有到达模型的失败也算进请求次数；费用是 0，不受影响。
- 在终端里接着用同一个 Codex 对话时，那部分用量会算进任务的下一轮，两边分不开。Claude Code 分得开，见 5.42。

### 5.90 依赖包：看清用了哪些（FR-126）

取舍见 [ADR-0052](adr/0052-read-lists-of-packages.md)，后面几步见[方案](plans/2026-12-25-packages.md)。现在做好的是名单：npm、pnpm、Yarn、Cargo、Go 和 Dart（含 Flutter）。

**名单从哪里来**

- Git 列出全部文件（`Git::file_names`），从中挑出认识的文件名（`domain/packages/files.rs`），再读旁边的锁文件，被忽略的也读（`git/small.rs`，每个文件夹只查一次是不是链接）。`node_modules` 里面的、`cargo vendor` 放进来的（旁边有 `.cargo-checksum.json`）和 `go mod vendor` 放进来的（`vendor/modules.txt`）不算项目自己的。
- 一个锁文件一组。没有锁文件的清单，归到上层最近的、锁文件里有它名字的那一组；Cargo 的工作区没有锁文件时按位置归。都不是就自成一组，并写明旁边没有锁文件。
- **npm**：读第 2、3 版格式。谁是直接用的，按 Node 的办法从清单所在的文件夹逐层往上找 `node_modules/<名称>`。许可、只在开发时用、安装脚本和系统，锁文件里都有；没写安装脚本就是没有。
- **Cargo**：锁文件不分用途。从各个清单的普通依赖和构建依赖出发，能走到的都算“要用到”；只从开发依赖走得到的，才是“只在开发时用”。走到项目自己的另一部分就停，它有自己的清单。少了清单时写“未知”。同一个包有几个版本时，用清单里写的要求（`version.rs` 的 `fits`）区分是哪一个。
- **`package.json` 的三种锁文件**：清单只读一次（`package_json.rs`），锁文件各有一个模块，都满足同一个 trait `Locks`：哪些文件夹是项目的一部分，以及最后的名单。
- **旁边有几个锁文件时**（例如换成 pnpm 以后，npm 的旧文件还留着），用 `package.json` 里 `packageManager` 写的那一个，没有这个字段就看较新的 `devEngines.packageManager`。都没有写，或者写的那个没有锁文件，就按 npm、pnpm、Yarn、Bun 的顺序取第一个读得出来的；前面的读坏了（例如留着冲突标记）也往后找，坏在哪一行照样写明。没有用上的都写出来：没人说用哪个时是错误码 970，已经定下来的（包括 `npm-shrinkwrap.json` 旁边的 `package-lock.json`）是 974；写的那个没有锁文件是 975。这三种只说明名单取自哪里，不算没读全。
- **pnpm**：读 `lockfileVersion` 9（pnpm 9 到 12 写的）和 6（pnpm 8），12 和 9 一样。锁文件写明每个部分选中了哪一条，不用猜；是不是只在开发时用，从各部分的普通依赖和开发依赖分别往下走得出。写着 `catalog:` 的，换成锁文件里记的要求。pnpm 11 起，文件里可能有两份文档：前一份只取 `configDependencies`，pnpm 自己不算。第 13 版还是试验，写“还不支持”。
- **Yarn**：第 1 版是它自己的格式，第 2 到 4 版是 YAML。条目的名称就是清单里写的要求，按原文去找。第 2 版起，锁文件里写的是换过以后的要求，所以先按项目自己的规则换一遍（`yarn/rules.rs`）：根清单的 `resolutions`，和 `.yarnrc.yml` 里的 `catalog`、`catalogs`。那个文件里可能有令牌，所以没有这两项就不拆开，有也只留这两项。还是找不到，就标在同名、合乎要求的最新一条上，都不合就标在最新一条上，写“很可能是这个版本”（`probable`），不另算一个，也不从它往下推；连同名的都没有，才是“版本未知”。原文里可能有密码，所以清单这一边只留一个由原文算出的数（`Ask::sign`）。要由使用者带来的（`peerDependencies`）Yarn 不装，所以不从它出发；项目里别处要的同名包只有一条时，把要求记在那一条上。第 1 版不写有哪些部分，按 `package.json` 的 `workspaces` 判断。有一条没人用，或者有一条对不上，就说明少看了什么，这时“只在开发时用”写“未知”。Yarn 自己打的小补丁（`patch:`）和原来的包算一个。
- **Go**：没有锁文件，版本就在 `go.mod` 里。`// indirect` 的是带进来的；写在 `tool` 里的算直接用的，虽然 Go 也给它标 `// indirect`。`go.work` 里的几个模块一起编译，所以合成一组，版本取最高的；它常被忽略，所以自己去每个模块的上层找。`use` 指到项目外面、或者那里没有 `go.mod` 时，写明少了哪一部分（错误码 971）。`replace` 换成别的模块时显示换过的，换成本机文件夹的算自己的代码。Go 不写哪些只给测试用，一律“未知”；下载和编译都不运行包里的代码，这是 [Go 的承诺](https://go.dev/blog/supply-chain)，所以写“不会运行脚本”。
- **`go.sum` 不当名单用**，它会留着没在用的版本。只在 `go.mod` 是 Go 1.16 或更早的写法时读它：里面有 `go.mod` 没写的模块，就说明名单不全（错误码 967）。
- **Dart**：`pubspec.lock` 写明了直接、开发和间接，但不写谁带来谁。间接的包只有在项目全是普通依赖、或者全是开发依赖时才说得准，否则“未知”。只写在 `dependency_overrides` 里的不算直接用，写“只指定了用哪个版本”。锁文件写着开发依赖的，可能同时被普通依赖带进来，这一点它不写，所以仍算“只在开发时用”。
- **Dart 的工作区**：写着 `resolution: workspace` 的归到上层的工作区。pub 只按锁文件旁边的那份清单分类（见 pub 源码的 [`SolveResult`](https://github.com/dart-lang/pub/blob/master/lib/src/solver/result.dart)），里层清单直接要的也写成间接。所以这时谁直接用、是不是只在开发时用，都看全部清单：有一处是普通依赖就不是“只在开发时用”。工作区里有普通依赖时，pub 写成间接的包即使有清单在开发依赖里直接要它，也可能同时被带进来，所以写“未知”；一处普通依赖都没有，才写“只在开发时用”。带进来的一律“未知”；少读了一份清单时，“只在开发时用”也写“未知”。
- 随 SDK 来的（例如 `flutter`）没有自己的版本，锁文件里的 `0.0.0` 不显示。
- 同一个包、同一个版本、同一个来源，不管放在几处都算一个。项目自己的部分不进名单，只写有几个。
- **要求和锁定的版本对不上**（改了清单，还没重新安装），npm 和 Cargo 也写“很可能是这个版本”。只在看得懂要求、并且没有一处合得上时才写：`latest` 这样的名字、根清单 `overrides` 里有的包、`peerDependencies` 都不算对不上。
- pnpm 的锁文件里少了一条被用到的，就推不全，“只在开发时用”写“未知”。
- 改过名的包显示真名，详情里写项目叫它什么。清单里写的是网址时不显示，里面可能有密码。别处的网址去掉 `用户名:密码@` 再显示，只在一处做：`domain/packages/text.rs` 的 `Text`，截断时去一次，发给界面时再查一次。

**怎么显示**

- 先说结论：“直接用了多少个，它们又带来多少个”，再说包是什么、为什么值得知道。每组先列直接用的；带进来的收起来，点开才看。每行只有名称、版本、许可和特别之处，点一下才有整句的说明。
- **不知道的写“未知”**。整组都查不到的（只有 npm 的锁文件写许可）在名单下面说一次，不在每行重复；每种文件缺什么写在 `lib/packages.ts` 的 `LIMITS`。没读全时写明实际可能更多。
- **不支持的不能像“没有”**：别的语言单独一张卡片；Bun、太旧或太新的锁文件仍列出清单里直接写的包，并说明为什么没有版本。
- 坏文件只影响自己那一组，写出文件和行号。
- 窗口最下面写明没有联网，也没有发出任何东西。

**最外面的一层：不管文件里有什么，6 秒内一定有回答**

- 一次请求的查找、读取和拆解都在**一个自己的线程**里（`workspace/packages/lane.rs`），整个程序同时只有一个。请求最多等 6 秒，包括等前一个做完；到时就回答 973，迟到的结果直接丢掉。
- 用 `std::thread`，不用 `spawn_blocking`：退出程序时，Tokio 会等后一种做完。
- 下面的预算在正常情况下早就让它停了。这一层管的是预算漏算的写法，所以加新的读取时，不要绕开它另开线程。

**工作量**

文件是别人写的，想不全有多少种写法能让程序算上几小时或占满内存。所以不给每种写法单独加上限，而是全部读取共用一个预算（`domain/packages/budget.rs` 的 `Budget`）：

- **每一步都算**：看一条、比较一次、拆开一段路径、读或留下一个字节，各算一步。凡是对文件内容的循环都写成 `budget.each(…)`，留下的文字都经过 `budget.text` 或 `budget.whole`。加新的包管理器也照这样写。
- **用完就停**：所有循环自己结束，读到的照常显示，那个文件写“太大或太绕”（错误码 973）。没做完的一步不会留下错误的结论。
- **先后分开**（`engine/packages/allowance.rs`）：一个文件最多 1.5 亿步，一次读取最多 4.5 亿步，拼名单另有同样多。一个文件最多留下 120 MB，和文字一起占地方的也算。一个 1 万个包的锁文件约用 2,000 万步，拆的时候约占 25 MB。一个坏文件最多用掉剩下时间的三分之二，后面的好文件照样读得到。
- **时间也有上限**：查找和读文件合计 3.5 秒，拼名单 1.5 秒，每 1 万步看一次钟。窗口关掉时马上停（`EndsWithRequest`）。
- **给库的内容也算**：YAML 库自己没有上限，所以一个字一个字地给它。它找到一个值之前读得越远，每个字算的步数越多。TOML 库停不下来，也不限内存，所以先把文件过一遍（`depth.rs`），太大或太绕的不交给它。
- **文字只存一份**：`Text` 读的时候截断，之后只传指针；适用的系统也一样（`Arc<Systems>`）。
- 测试数的是步数，不是秒。`engine/packages/tests/nasty.rs` 给六种包管理器各生成一组又宽又密、又长又深的文件，还有每个字段名互相套着的，检查步数、留下的文字，以及旁边的好文件还读得到。

**上限**

| 什么 | 多少 |
| --- | --- |
| 清单 | 500 份，外层文件夹的先读；每份 1 MB，合计 4 MB |
| 锁文件 | npm 32 MB，pnpm 和 Yarn 16 MB，`go.sum` 8 MB，Cargo 和 Dart 4 MB；一个项目合计 100 MB |
| 全部锁文件一起 | 最大的三个那么多：每个文件按它占同类上限的几分之几算，加起来不超过 3，所以几百个小的都读得完。外层的先读，后面读不下的写明（错误码 972） |
| 名单 | 200 处，先留外层文件夹的，写明另外还有几处；20,000 个包，文字合计 10 MB，先留直接用的，总数照写 |
| 逗号、括号、换行等 | 锁文件：npm 200 万个，pnpm 100 万个，Yarn 60 万个，Cargo 和 Dart 30 万个，`go.sum` 20 万个；每份清单 5 万个。YAML 单独一个 `\r` 也算换行 |
| YAML 的值 | 换行和逗号上限的 3 倍，由库认出多少就算多少 |
| 名称、版本、要求 | 300 个字，读的时候就截断。几千条共用的一段文字只存一份（`packages::Text`） |
| 一个包的不同要求 | 10 种 |
| pnpm 的文档 | 项目的那份前面最多一份 |
| TOML | 4 MB；`a.b.c` 最长 8 段；全部键和标题合计 5 万段（约 8,000 个包）；`[a.b]` 这样的标题 2,000 个。见 ADR-0052 |
| YAML 的层数 | 40 层。代表另一个值的写法（`&a` 和 `*a`）和以 `%` 开头的行一律不收：没有包管理器会写，却能让很小的文件变得很大 |
| `go.work` | 前 500 个 `use`；放在 60 层以内的文件夹里 |
| 往上找锁文件、工作区和 `go.work` | 60 层；放得更深的清单不读，写明只读了一部分 |

读完一个文件就拆开，只留需要的，再读下一个。超过上限就写明，不会悄悄少掉。

### 5.91 更新依赖包（FR-127，还没做）

已经定下的：由本机的包管理器在只放清单的干净文件夹里改锁文件，看过改动才放进单独的分支，安装脚本默认不运行，检查要另外点。步骤和理由见[方案](plans/2026-12-25-packages.md)第 7、8 步。做的时候在这里写清楚。

### 5.92 图和公式（FR-128）

取舍和试验结果见 [ADR-0053](adr/0053-diagrams-and-formulas.md)。

- **写法和 GitHub 一样**：图是 `mermaid` 代码块；公式是 `$…$`、`` $`…`$ ``、`$$…$$` 和 `math` 代码块。
- **什么算公式**只写在 `lib/formulas.ts`。开头的 `$` 前面不能是字母或数字，后面不能是空格；结尾的 `$` 前面不能是空格，后面不能是字母或数字；数字后面跟着单词、又没有公式才有的符号时当作价格；以 `${` 或 `$(` 开头、结尾的 `$` 后面又是同样括号的，是两个变量或命令；公式里不许有反引号。所以“$5 到 $10”、`$HOME` 和 `${A}/${B}` 都是普通文字，`$f$(x)` 是公式。超过 5000 个字符的不算。
- **只给项目自己的文字**：显示文字的部件要主动传入 `figures`，默认只显示源码。AI 的回答不传。
- **都在后台画**（`lib/figures/drawer.ts`）：一次一个，图最多 8 秒，公式最多 2 秒，超时就停掉 worker，下一个用新的。worker 没加载成时重试三次。画好的留在内存里（60 张图；公式按大小算，共 20 万个元素），新图加载好才换掉旧的。编辑时没变的段落不重建，变了的保留名字（`Blocks` 的 `useLasting`），所以在上面插入一行，下面的图不动。
- **图是图片**：`<img>` 显示 SVG，脚本、链接和网络图片由浏览器挡住。`securityLevel`、主题、字体和上限只有程序能设，图里的 `%%{init}%%` 改不了。
- **公式是 MathML**：`lib/figures/mathml.ts` 按允许清单逐个抄成元素。样式的值不能带括号，所以写不进地址、变量和函数。放公式的那一段会裁掉伸到外面的内容。
- **公式的元素只能由窗口自己建**，几百个字符就能写出上百万个，所以另有上限：一条公式最多 3000 个元素、60 层（`formula.ts`；层数单独限制，因为方框套方框时，每一层都要把里面重新量一遍）；一页合计 5 万个，满了以后只显示源码，并说一句。快要滚动到的才建，每次最多 1500 个，之间让窗口先画一次（`turns.ts`）。
- **颜色**来自各界面的 `--v-*`（`lib/figures/colours.ts`），分类用历史图的六种线色 `--v-lanes`。主题或对比度变了就重画，画好之前保留旧的。时序图里 `rect` 和 `box` 的底色由作者指定，字却是界面的颜色：看不清时把底色往背景调，直到字的对比度有 4.5、线有 3。其他图由库自己换字色。
- **太长的图**（源码超过 1 万个字符）先显示源码，点“画出来”才画。快要滚动到的图才开始画。
- **写错时**显示源码，用一句话写明第几行、哪几个字，其他内容照常。编辑时公式马上跟着变，图停顿 0.4 秒才重画；新的画好之前都保留旧的，所以不闪。
- **没加载出来时**（多半是程序更新了，旧窗口要的文件已经不在）：图的位置给出“重试”和“重新加载窗口”；公式留着源码，整页只提示一次，带“重新加载窗口”。更新之后窗口本来就会自己重新加载，或者提醒（5.37）。
- **宽的图**先缩小到放得下，只要图里最小的字在屏幕上还有 11 px，字号从画好的图里读；还放不下就在自己的框里滚动，还有内容的那一边淡出（`parts/useMore.ts`，和标签栏共用）。点一下放大（5.13）。下面能展开和复制源码。对比时最多缩到一半，尽量看全；两张图看不出改了哪里，所以有改动的直接列出源码并标出不同的词，公式用下划线标出。

### 5.93 工位：谁在做什么（FR-129）

看板最上面切换到“工位”。样子见[工位的说明](plans/2026-12-25-desks-design.md)，现在有平面版、立体版（5.116）和额度那一行（5.96、5.97）；暂停和说话在后面几步。取舍见 [ADR-0054](adr/0054-desks-are-computed-from-time.md)。

- **一个对话或子代理一个工位**。数据是 5.61 的同一份记录，没有另外读一遍。`GET /board/desks?since=…` 给出每个工位的一段段时间（`Spell`：从何时到何时、什么状态、在做什么、第几步），页面只按时刻去查。
- **接续过的对话还是一个工位**（规则在 `domain/work/goes_on.rs`，合并在 `whole.rs`）：对话很长时，Claude Code 会另开一份记录接着写，开头抄一段上一份最后的消息，旧的那份不再更新（2026-12-26 查证）。记录里没有公开的说明，所以只看两份里有没有编号相同的回答：
  - 抄完以后只有一份有新的回答，就是同一个对话。工位用最新一份的编号，以前几份的经过、子代理和任务都归它，抄来的只算一次；`before` 列着旧编号，页面、任务和往来里的旧编号都通到这个工位。
  - 两份后来都有新的回答，就是分出去的另一个对话，各有工位；共同的开头只算在原来那个上。用户在旧的那份里最后打的、没有得到回答的字不算新回答。
  - 代替回答的报错（额度用完、没有登录）不算回答，两份里都有也说明不了什么；连它前面那句提问也相同，才当作抄来的。报错的编号加上时间才算同一个（`id_of_error`）。
  - 中间一份不见了、两头又没有相同的回答，就不合并。Codex 接着写同一个文件，不用合并。
  - 工位、侧边栏的灯，和“对话”那一页的列表、关系图、时间线都这样读（`Workspace::whole_talks`）。旧编号也打得开同一个对话，目标取自第一份记录，步骤取自最后一份。分出去的那个写着从谁复制来的，关系图上仍有一条线。
  - 看板的卡片用同一条规则，见 5.122。还没重新读取的看板记着旧编号时，页面用 `before` 找到现在的对话（`lib/actors.ts` 的 `goesBy`）。
- **重名的工位**在名称后面写上时间：已经停下的写最后做到几点（“到 00:04 为止”），还在做的写从几点开始（`lib/desks.ts` 的 `lastSeen`）。不重名就不写。
- **桌上的名牌**（`lib/nicknames.ts`、`features/desks/DeskNick.tsx`）：每个对话和子代理按最原始的对话编号（`before[0] ?? id`）算出一个固定的多语言昵称，刷新、重启、换电脑和切换界面语言都不变，不用 `Math.random`。名单按 20 种语言均等分组（含中文拼音与汉字），先选语言再选名字，长度最多 18 个字符，避开模型品牌、角色词、宗教人物和常见名人组合；俄语和波兰语的姓氏随名字阴阳一致。`namesFor` 按先来后到（最早开始时间优先）分配，撞名顺延，保证同一间办公室里不重名。显示时用 `<bdi>` 隔离从右往左的阿拉伯语和希伯来语，标上 `translate="no"` 和对应的 `lang`。名字写在桌子上的牌子上，深底浅字（`--m-plate`，浅色和深色主题一样：深色里用浅色牌子，八块就是整屏最亮的地方），不写进旁边的说明框（所有者 2026-12-27：“想要的是在桌子上，而不是在气泡框里”）：立体版立在桌沿，从桌沿下面一点开始并向后仰，这样不挡屏幕和后台的小方块，字按牌子的大小画，太长就缩小；平面版立在每张桌子的上沿；小卡片上是同样的牌子。画里的字读不出来，所以名字仍留在页面上给读屏软件，先读标题再读昵称。昵称只在工位里显示，不写进看板卡片、对话标题或项目文件，也不发给服务，设置里不加开关。
- **状态**（`domain/work/desks/spells.rs`）从上往下，第一条符合的生效：

  | 记录里有什么 | 状态 |
  | --- | --- |
  | 提问没有回答、计划等着看，或本程序的任务在等批准，对话还开着 | 等你决定 |
  | 这一轮结束了，最后一行问了用户，对话还开着，没过一天，标题没写 `[done]` | 等你决定，写出问题 |
  | 它的命令在队伍里，没有别的在做 | 在排队 |
  | 这一轮没结束，10 分钟内有动静，或有东西在跑 | 在做 |
  | 这一轮结束了，后台或它派出的还在做 | 在做，写“在等…” |
  | 最后一次回答出错；或后台最后结束的一项失败，同一条命令之后没有通过（在前台重跑也算），清单也没做完 | 失败了 |
  | 这一轮结束了，问的是派它的那个，或已经没人能回答；或清单没做完；或被停下 | 停下了 |
  | 这一轮结束了，标题写着还没完，例如 `[WIP]`、`[waiting]`、`[paused]`、`[TODO]` | 停下了，等你接着说 |
  | 这一轮结束了，清单做完或没有清单；标题有 `[done]` | 做完了 |
  | 这一轮没结束，对话关了，或 10 分钟没有动静 | 不清楚 |

- **问了用户的话排在后台前面**（`question.rs`、`quotes.rs`，所有者 2026-12-27 反馈“不会及时出现”）：智能体问完要等回答才往下做，所以后台还有东西在跑、派出去的还没做完，都不盖过它。以前写“在等…”，要等后台跑完，问题才出来；没有后台时也只写“停下了”，不进“要你处理”，灯也不亮，和“对话”列表里的“等你回答”对不上。子代理问的交给派它的那个。
- **Codex 的提问工具**叫 `request_user_input`（`tools.rs` 的 `CODEX_ASKS`），参数和 Claude Code 的 `AskUserQuestion` 一样有 `questions[].question`，记录和钩子里都当作提问。Codex 不写自己关没关，所以没人答的提问保留一天，和文字的提问一样。2026-12-27 在 Codex 0.180 的程序里查到这个名字，参数照公开源码写，还没有遇到真的记录。不等回答的 `request_user_input_async` 没查到格式，不当作提问。
- **怎样算问**：最后一行以“?”“？”结尾，或者中间有一句问话，后面接着写推荐，例如“现在推送吗？推荐试完再推。”。引号、括号和代码里的问号是别人的话或网址，不算。2026-12-27 数过一台电脑上十天的 2182 个回答：592 个以问号结尾，71 个是后一种，以前都写成“做完了”；没有一个只是引用。行太长时从问的那一句开始显示。
- **最后一步随回答结束**：智能体说完话时，常把清单的最后一步留在“进行中”，由它自己的程序打勾，记录里不写。所以说完话以后，只剩一步并且这一步正在做，就算做完；还没开始的、剩两步以上的不算，被停下或出错时也不算。工位和对话清单用 `domain/work/plan.rs`，看板和对话详情用 `engine/talks/tasks.rs` 的 `end`，两处是同一条规则。一次回答在记录里可能占两行，两行都写着结束，所以做完的清单留到下一次提问才清掉。
- **不猜**：有开始、没有结束的，对话关了就写“不清楚”。没有清单就不写第几步，也不写百分比。同一条命令 7 天内通过过两次以上，才写“大约还要…，平时…”。
- **超过 3 分钟没有动静**、又没有命令在跑时，写“已经 6 分钟没有动静，也许在等你允许”。在别处开的对话停在权限询问上，记录里看不出来，所以只这样说，不标橙。
- **子代理交了活又被叫起来**（发消息给它）：它的记录接着写，所以又算在做；第一次的结果只管第一次。派它的对话已经说完话时，也写“在等…”。
- **后台每一项各有结果**（`items.rs`）：一项失败时，成功的仍然是勾。只列这一次要求之后开始的，和还在跑的。
- **排队**（`stays.rs`）：排队的记录不写是谁的。开始和用时都和某条命令对得上（各差 5 秒以内），并且只有一条对得上，才算它在排队。在前台等的命令也列在“排队”那一行（`beside: false`），但不算后台的一项。
- **分支**取它最近提交到的那个，因为子代理常用 `git -C` 在别的工作树里做，记录里的分支是它出发的地方。
- **谁围着谁**（`lib/seats.ts`）：标题标着 `PM` 或派出过对话的是带队的，坐主位；它派出的对话和子代理围着它，别的对话坐在后面，不连线。有两个带队的时上面出现切换，前面写着“看哪个对话带的队”，窄的时候写在按钮上面；“要你处理”始终是全部的。子代理派出的子代理只写个数。
- **最多 PM 加 6 个**，其余收成“另外 3 个对话”。要用户处理的、失败的、在做的先有座位，已经结束的先让出来；坐下的不动，回放时也还是这几个。
- 从今天零点算起，不足 12 小时就往前补到 12 小时。每 5 秒读一次，内容没变就不重画；上一次没回来就不发下一次（`useResource`）。
- **记录只读新增的部分**（`talks/follow.rs`）：读到哪里、读懂了什么都留在内存里（三天没人要就丢掉，见 5.124），下一次从那里接着读；前面 256 个字节变了就从头读。看板也这样读。小卡片用工位刚读过的那一份（`desks/seen.rs`，8 秒内）。没有允许读取的对话不显示，页面写明在哪里打开。
- **算一次要多久**：页面开着就每 5 秒算一遍，所以每一段休息都要看的时刻只解析一次（`desks/beside.rs`），不在循环里反复解析。
- **宽度按这一页自己的算**（容器查询）：900px 以上三列，640 到 899 两列，再窄一列。只有一列时，不归带队的那几个排在最后，和带队的一样靠最左边，连线不会从它们身上穿过。
- **形象**自己画（`Face.tsx`）：Claude Code 是一个说话的气泡，Codex 是坐在箱子里的人。不是官方标志。带子的颜色跟着座位走，时间轴上是同一种颜色。现在只有睁眼和闭眼两种：不清楚、停下和还没来的闭眼，其余都睁着；等你决定和失败的脸留给立体版那一步。

### 5.94 要你处理和小卡片（FR-130）

- **橙色只表示要用户处理**（`needs.rs`）：提问、等着看的计划、等批准。有带队的时，失败、撞车和比平时久很多先归它，工位上只是红色；额度用完、没登录、磁盘满是例外，因为智能体修不了。没有带队的，这几种都归用户。
- **比平时久很多**：有 3 次以上可以比，超过最久那次的两倍，并且多出 10 分钟。
- 关掉的对话里的失败不再要求处理，工位上仍是红的。Codex 不写对话关没关，一小时没有动静就不知道了：额度用完、没登录和磁盘满仍然列着，因为只有用户能处理；别的失败不列。
- 工位的待办按等待时间排列，首条编号和工位上一致。接着列本项目的读许可和对话访问申请，以及本项目和工作目录待批准的 Git 命令。待处理的保留额度提醒在最后。Git 申请写出操作种类，互看互问会标出目标对话（`Needs.tsx`、`requests.tsx`）。没有对话工位时也能打开这些申请。
- **小卡片**（`DeskCard.tsx`）在工位旁边，页面窄于 640px 时换成窗口。时间轴仍然能拖，卡片跟着变成那一刻的内容。`Esc` 或点空白处关闭，焦点回到打开它的按钮。
- **原文只在打开小卡片时才取**（`GET /board/desks/{agent}/{id}`，[ADR-0055](adr/0055-words-only-for-one-desk.md)）：交给它的任务、说过的话、往来的消息，每段最多 300 个字，先遮住密钥，不写日志。按 Markdown 排好再显示（`Said.tsx`），不加载网络图片。工位那一份里只有两样原文：等用户回答的问题，和最后一句问话。

### 5.95 时间轴和回放（FR-131）

- 横着的一人一条线：派活时从第一条线分出去，合并时并回来。线的粗细、虚实和图标表示状态，不只靠颜色。窄的时候换成竖着的，一行一件事，最近的在上面。
- **整页的样子由时刻算出来**，不由动画推着走：往回拖和往前放到同一刻，结果相同（`desks.test` 从两个方向各查一遍）。
- 回放把整段时间放成约 35 秒。关掉动效时每半秒跳一次，没有沿着线移动的图标。现在收到的新消息，图标沿着连线走 1 秒。
- 滑块是普通的 `<input type="range">`，盖在图上面：能拖、能用方向键（一下 1 分钟），读屏软件读出时刻。
- **合并**（`merges.rs`、`Git::moves`）从分支的 reflog 看：某个工位的提交在哪一步进了带队的分支、常用分支或检出的分支，就是那时合并的，解决过冲突的和快进也认得出。每个提交只算第一次到达：`next` 已经有了，`main` 再快进不是另一次合并。有人在自己提交过的分支上合并，而带队的当时没有在跑命令，是他在跟上别人，不算。变基或压缩过的提交编号变了，认不出来，不显示。
- 不是今天的时刻写上哪一天，例如“昨天 22:40”（`lib/moment.ts`）。图上面的小时只有第一个写哪一天，它旁边和最右边放不下的不写字，只留竖线（`lib/deskTimes.ts` 的 `ticksIn`）。

### 5.96 额度的预测（FR-132）

取舍见 [ADR-0056](adr/0056-forecast-from-kept-readings.md)。规则在 `domain/pace`，和页面无关；`/plans` 的每个 `windows[]` 带着算好的 `pace`。`T` 是一期的长度，同一套规则适用于 5 小时和每周。

- **读数**：`Plans::learn` 是唯一的入口，三处都经过它：打开的窗口定时查、任务结束后查、Codex 干活时自己报。重置时刻差 5 分钟以上算新的一期；没到重置却少了 3% 以上，说明提前放开了，之前的作废，开头也不再当作 0。时钟往回拨 5 分钟以内不算新的一期，按最后一次读数的时刻记。
- Antigravity 套餐在额度读到后最多每 24 小时后台查一次，手动刷新超过 10 分钟可再查。同一时间只查一次。没读到就留着上次的名字，退出登录才清掉。页面先显示额度，再读取套餐结果，重开可立即用上上次存的名称。
- **读不全不当作没有**：有订阅却没报额度，算这次没读到（`agent_failed`），旧的读数和百分比都留着，设置里写“这次没读到”，不写成没登录。Codex 干活时只报刚用到的那一种，所以只更新那一种（`Plan::update`），别的不动；只有完整的回答才能去掉一种额度。
- **说好的时刻到了**：预测的用完时刻已过，又没有新读数，就当场再读一次，同一期只多读这一次（`Plans::is_overdue`），没人回答也不再问。页面在那一刻改写成“大概已经用完了”，不再倒数。
- **速度**：主线用最近 `T/7`（43 分钟、一天）的速度。低的一端取它和整期平均中较慢的，高的一端取较快的，再各加减读数四舍五入的误差。
- **不说的时候**（`unclear`）：没过完 `T/20`；读数前后不到 `T/60`；超过 30 分钟没读到新的；不知道几点重置，或者重置时刻和长度对不上。它不算报警，也不算够用。已经用完的不受 30 分钟限制，因为重置前不会变。

| 档 | 开始 | 结束 |
| --- | --- | --- |
| `tight` 刚刚够 | 重置时到 93% | 低于 88% |
| `short` 会提前用完 | 比重置至少早 `T/30`（10 分钟、5.6 小时）用完 | 撑得到重置 |
| `pressing` 很急 | `short`，并且已用 90% 或 10 分钟内用完 | 同左 |
| `empty` 用完了 | 100% | 重置 |

`cut` 是要撑到重置得少用百分之几，进到 5 的倍数。它按速度算，不知道是哪个对话用的，所以页面只说“先停不急的”。

### 5.97 额度那一行和警报（FR-133、FR-134）

工位的 `DeskPaces` 在“要你处理”下面，平面和立体共用。窄窗口先收成一行，展开才看图。主数字写剩余，已用放在副行。用量页在剩余额度条上用斜纹标出留给自己的部分，虚线标提醒位置。

- **平时一行**：账号、剩余多少、重置时约多少、一个标签。宽窗口偏紧或报警时自己展开；用户展开或收起过就听用户的，直到有新的事：更糟了、升到很急、另一种额度或另一个账号也报警、下一期又报警（`isRowOpen` 按“哪一种额度、哪一期、哪一档”比）。缓下来以后，那次的选择作废。在设置里关掉提醒的订阅只写结果，不展开也不跳。
- **每个账号一格，位置固定**，按名称排。一个账号有几种额度时先显示没看过的警报，再是最急的（很急排在会提前用完前面），一样急时显示最短的。点一下能切换，选了就停在那一种，直到有新的事（`shownOf`）。Antigravity 有两组时保留英文组名原文，收起的一行同时写明周期和组名，卡片里拆成“组”和“周期”两组切换（`windowGroups`）；有三个及以上账号时，容器窄于 1200px 竖向排列（`data-many`）。
- **颜色**：够用是绿标签，刚刚够是黄（和 Git 标签同一组黄），会提前用完和用完了是红。橙色留给要用户处理的事。每一档另有图标和文字，“没额度”的那段画斜线。
- **图**：实线是读到的，点线是第一次读到之前按平均画的，虚线是预测，浅色的面是范围。点标的是最后一次读到的时刻。
- **报警**：副行显示倒数，90 分钟以内按秒走，更长的写小时或天。边上的光两秒亮暗一次，很急时一秒一次，字和底色不闪。只给一句做法，“看谁用得多”打开用量；还不能从这里停下智能体，所以没有“先停这几个”。
- **只说一次**：“知道了”按账号、额度、这一期和档位记在页面里，光停下，红色标记留着；升到很急再亮。看不到那一格时用一条提示说，同一期同一档只说一次；看不看得到是当场量的（`lib/inSight.ts`）：没打开工位、收起了、滚走了、被弹窗盖住、窗口不在前面，都算看不到。读到数字后先等 1.5 秒，免得刚打开页面时那一行和提示说同一件事。正在报警的额度不再另外提示“只剩 20%”（`lib/plans.ts` 的 `planNews`），没报警的照旧提示；桌面窗口不在前面时，它也会成为系统通知。读屏软件在变糟时听到一句，数字变了不念。
- 还没读过额度时写一行并给“现在读”，因为读要启动智能体。有一个账号读不到、也没有旧数字时，下面另起一行写明是谁的，并给“重试”；读得到的照常显示。没有订阅的不显示这一行。
- 自己展开、收起或按钮消失时，焦点如果在里面，就移到展开或收起的按钮上。

### 5.104 跟随外部智能体（FR-143）

从工位去接上智能体时，设置定位到跟随或 Git 询问的对应区域，短暂标出。手动换页从头开始，分页固定。两套界面共用动效设置。

取舍见 [ADR-0060](adr/0060-hear-agents-through-hooks.md)，核对过的事实见[方案](plans/2026-12-25-follow-agents.md)。还没有用真的 Claude Code 和 Codex 跑过。

```
 智能体 ─每一步─► owo-git-agent agent-step ─ 丢掉原话 ─► POST /agents/steps ─► Live（只在内存里）
                    没有 ear.json 就马上结束                                      │
 工位、对话、灯 ◄── 记录算出的每一段，最后一段换成钩子说的 ◄──────────────────────┘
```


- **一步**（`domain/follow` 的 `Step`）：谁、什么时候、在哪个文件夹、发生了什么。`Deed` 只有工具的种类、改的文件、命令的类别和 Git 操作的种类，没有地方放原话。`engine/follow/event.rs` 把两家的消息变成它，用的名字和读记录时是同一份（`talks/log/tools.rs`）。
- **状态**（`live.rs`）：思考中、在做、等你、说完了、被打断、出错、不清楚。消息会晚到、乱序或丢失：结束先到的那一步不算；一轮结束后 0.5 秒内才到的开始算上一轮的；请求许可过 6 秒没有动静才算等你，提问和等着看的计划马上算；没有东西在做、10 分钟没消息就是不清楚。Codex 的一步失败或被拒绝时没有消息，所以记录里已经结束的那一步也算结束（`Live::settle`，两家的编号在钩子和记录里是同一个）。电脑的时间往回调了，就从新的时间重新记。最多记 500 个对话和子代理，一天没消息就忘掉。
- **命令 `agent-step`**（`tell.rs`）：在 `main` 的最前面，先于命令行解析和 tokio，所以很快；它不在 `--help` 里。读完消息才结束，免得智能体写进断掉的管道；总共最多等服务 0.2 秒；不打印，永远成功。Windows 由 `owo-git-agent-start.exe` 自己做完，不启动另一个程序，也不弹窗。
- **接口**：`POST /agents/steps` 不经过界面的令牌，只认 `ear.json` 的钥匙；那把钥匙也打不开别的接口。每一步在日志里只算“读取”，默认不写。
- **版本**（`version.rs`）：Claude Code 2.1.335、Codex 0.150 起才有 `Interrupt`。Windows 上的 Codex 要 0.180：在它的源码里核对过，这一版会藏起钩子的窗口，也认得 `async`。更旧、找不到程序或看不出版本时不写，并说明原因：旧版本怎么对待不认识的设置，没有核实过。问版本要启动智能体，所以只有设置页问（`GET /agents/hooks/setup`），答案留一分钟，写之前一定重新问；工位和清单用的 `GET /agents/hooks` 只读文件。
- **设置里的条目**（`entry.rs`）：每个事件的最后一组，同一条命令。外面包一层 `/bin/sh`，程序不在、出错或被杀掉时都安静地成功。Windows 上没有 `sh`（`entry/windows.rs`）：Claude Code 不经过外壳，直接启动 `owo-git-agent-start.exe`；Codex 自己经过外壳运行并藏起窗口，可能是 PowerShell，也可能是 `cmd`，所以给它的是一行两边意思都一样的命令：`cmd /c if exist "程序" "程序" agent-step codex`。启动的是主程序，因为外壳不等没有控制台的程序。PowerShell 自己就要一秒左右，所以 Codex 的步骤在那里都写 `async`，只有结束时的两种要等。2026-12-27 在 Windows 虚拟机里照它的方式用两种外壳试过：三万字的消息和中文都一字不差，程序不在时安静地结束。装好的程序也走过一遍：接上、拦住 `git commit`、预演、拒绝并写中文理由，理由原样回到外壳外面。同一天所有者在真机上接上了真的 Codex。Codex 按位置记用户的确认，所以去掉时，后面有别人的就留一个空组，后面没有了再一起去掉。读不懂的文件不写。
- **别的一个字都不动**（`skills/patch.rs`，skill 的开关也用它）：不把整个文件重新排版，只在原文里插入、改掉或去掉自己的那几段，新加的照着旁边的样子写。写完再读一遍，内容和要的不一样就不写。写成一行的列表、空行、重名的键都留着，去掉以后和原来一字不差；只有本来就空着的一组（`"Stop": []`）会一起去掉。
- **别人刚写的不会丢**（`skills/settings_file.rs`）：新内容写好、存到硬盘以后，换上去之前再比一次；原文件变了就从头来，三次都碰上就不写，说明文件被改过。skill 的开关也这样写；给 MCP 改时限时只比一次，变了就不写。
- **命令以后不能随便改**：改一个字，Codex 就要用户重新确认。改了 `entry.rs` 的 `line` 或 `limit`，要在更新记录里写明。
- **钥匙**（`ear.rs`）：`ear.json` 里有端口和一把每次启动都换的钥匙，只有用户能读。没有要跟随的项目，或服务没开着时，就没有这个文件。
- **同意**（`workspace/following.rs`）：要允许读取这个智能体的对话，并且打开这个项目的跟随。项目里面的另一个项目要自己的同意，它的工作树放在别的项目里也一样。工作树没有自己的同意，在那里打开就是给它的项目打开。从列表移除项目，同意也一起收回；启动时去掉不属于任何项目的同意，因为没有人看得到它。文件写成工作树里的路径，项目外面的只留名字。
- **只用来显示。** 同一个用户的程序都能编造一步，所以不能因为它执行、同意或发送任何东西。
- **卸载**删掉程序后马上去掉两处条目：Windows 上的 Claude Code 没有外面那一层，留着会每一步都报错。`CLAUDE_CONFIG_DIR` 和 `CODEX_HOME` 在服务和终端里可能不一样，所以写过哪些文件记在 `followed.json` 里，去掉时一处都不漏。文件里没有 `agent-step` 就不用读懂；有而读不懂的留着，并写明是哪个。

### 5.105 工位和对话里的实时状态（FR-144）

- **只有一处判断**：工位、灯和对话清单都从 `Workspace::seat` 得到状态，不会一处说在做、另一处说完了。
- **只换最后一段**（`domain/work/desks/now.rs` 的 `follow`）：过去的仍然只看记录，已经结束的每一段都留着，少了一条消息也不会盖掉。记录比钩子新 2 秒以上就用记录的；说完以后，记录知道得更多（问了什么、剩几步、后台还有什么在跑），记录追上来就用记录的；同一步记录里有智能体自己写的说明，也留着。Codex 出错时没有消息，所以记录里的结束不早于钩子的最后一条时马上算数。
- **从本程序派出的任务**读的是同一份设置，也会触发钩子。它在等什么，本程序自己知道，不听钩子的；它要许可时在本程序里答，所以它和它的子代理从不写“问过你”。
- **按对话编号对上**：Claude Code 的子代理在记录里叫 `对话:编号`，钩子里的 `agent_id` 带不带 `agent-` 都认；Codex 的子代理是自己的编号。这一点来自文档，还没有用真程序核对。
- **被强行关掉的**不会说一声：记录说对话已经关了，并且 10 秒没有消息，就只看记录。Codex 不说自己关没关，只看得出一小时没动静；它问过你的那一步可能等得更久，所以那一步不因此消失，别的状态会。
- **“问过你，还没有下文”**（`Doing::AskedYou`）：用户在智能体的终端里答没答，两家都不说，所以不自己变灰。“标为已回答”（以前写“已经回答了”，看着像状态，不像按钮；所以按钮写动作、不带勾，旁边一句话说明点了会怎样）只改内存里的状态（`Live::answered`），带上看到的时刻，之后新问的不受影响；同一步再问一次又变成等你。
- **马上知道**：页面看得见、并且项目在跟随时，用 `GET /agents/news?after=` 等着（`engine/follow/news.rs`），有动静就重新读自己显示的内容。每次回答之后都停一秒再等，别的项目在忙时也一样。打开的是工作树时，用 `DesksView.project` 里项目的编号来认。和 `GET /agents/requests?after=` 是同一种做法。没有用一直开着的流：浏览器对一个地址最多开 6 个连接，藏起来的窗口也会占着。消息里只有项目编号，**“页面跟着它走”以后也用它**：收到后再去问这一步是什么。
- 每 5 秒的读取照旧，等不到消息时最多慢这么久。
- 项目在跟随时，每个还在做、在排队或在等你的工位写“实时”或“几秒前”；小卡片里不管跟不跟随都写。已经结束的不写。

### 5.106 每个项目一个灯（FR-145）

`GET /agents/lamps` 一次回答全部项目，给侧边栏用。规则在 `domain/work/desks/lamp.rs`，从工位的同一份状态得出，所以两处不会说得不一样。

| 灯 | 什么时候 |
| --- | --- |
| `waits` | 有一个在等你 |
| `works` | 没有等你的，有一个在做或在排队 |
| `limit` | 都没有在做，有一个额度用完了 |
| 没有 | 其余 |

- **不闪**：`since` 是不间断地做了多久，不随每一步变。一轮结束后等一会儿再灭，由画灯的一方决定（5.117）。
- **额度**：恢复时间取自已有的额度查询（`plans.json`），到点就灭。不知道时，下一次有动静或过一天才灭。
- **只看可能亮的项目**：钩子说有一轮还没结束的（包括额度用完的），10 分钟内有对话文件变过的，和上次亮着的，因为跑一小时的测试不写记录。一轮都结束了的不再读，直到又有动静（`Live::unfinished`）。
- **不启动任何程序**：侧边栏整天每 5 秒问一次。工作树从 Git 留下的小文件里读，不运行 `git worktree list`，所以也不会用到过时的清单；说到的提交在不在，灯用不着，不查（`Look::Brief`）。看板和工位仍然问 Git，因为它们还要认出已经删掉的工作树。
- **没打开跟随、但允许读取对话的项目**也有灯，慢几秒。每个对话文件的文件夹只读一次。
- 在别处的工作树里干活时，从它的 `.git` 文件找到所属的项目。
- 从本程序派出的任务也会触发钩子，按对话编号合并，不算两次；它在等许可时，灯是 `waits`。

### 5.74 看得见外部的智能体（FR-110）

“外部的智能体”指不是从本程序派出去的：用户在终端里自己开的 Claude Code、Codex，或者别的能用 MCP 的程序。

```
 智能体 ─► owo-git-agent mcp ── 每条消息都带上：谁、哪个对话、哪个文件夹 ─► POST /mcp
                                                                     │ 记一行，或者拒绝
 界面 ◄── 每 5 秒读一次 GET /agents/visits ◄── Visits（只在内存里） ◄──┘
```

- **名字是它自己报的**：较早的 MCP 版本只在 `initialize` 里说一次 `clientInfo`，2026-07-28 版起写在每个请求的 `_meta` 里。`bridge.rs` 记住前一种，统一写进 `_meta`，服务只读这一处。没法核实，界面写明这一点；没有报的显示“未知程序”。
- **名字不可信**（`Visitor`）：去掉控制字符、看不见的字符和改变文字方向的字符，合成一行，最多 40 个字。`claude-code`、`codex-mcp-client` 和 `antigravity-client`（2026-12-27 用 `agy` 1.6.4 实测）换成人们熟悉的名称，别的先用它的 `title`，再用 `name`。
- **一次连接一个编号**（`connection`）：`owo-git-agent mcp` 每次启动时随机生成。两个对话的名字一样时靠它分开，以后的“工位”和“接管”也用它。
- **合并**：同一个对话接着做同一件事算一行，记次数和失败的次数。做别的事、换了结果（允许或拒绝）就另起一行。最多 200 行。
- 窗口按智能体名称归成一行，没名字的按连接分。正在用的在前，每行写最近一次和本地今天的次数，跨日或记录不全时标下限。展开后合并相邻的相同动作，每次显示 10 条。连接和跟随的折叠状态保存在本机。
- **“正在用”**：正在回答，或者离最后一次不到 60 秒。只是连着、没有用过工具的不显示。
- **只记做了什么**：哪个项目、哪个工具、什么时候、为什么拒绝。不记参数和回答，不写硬盘，也不写日志。
- **不在任何项目里时写出文件夹**（`Elsewhere`，所有者 2026-12-27 反馈“看不到具体是哪个文件夹”）：`owo-git-agent mcp` 报的是智能体打开时所在的文件夹，之后它用 `cd` 走到别处也不变。所以分三种，每次读清单时重新判断：在一个没加进列表的 Git 仓库里，给“添加这个项目”的按钮；不在仓库里，例如装着几个项目的上一级文件夹，说明加不了、该在哪里打开；现在已经在列表里的，照实写。每个文件夹各占一行。看不见的字符用 `⟨U+202E⟩` 这样的记号代替，这种文件夹不给按钮。路径只在内存里，不写日志。
- **暂停在服务这边拒绝**（`refuses_outside`），在读取项目之前。开关存在 `outside-agents.json`，不放进设置：窗口保存设置时会整份写回，另一个还没刷新的窗口会把智能体又放进来。先写硬盘再生效，写不进去就报错。
- **从本程序派出去的任务不算**：它们有自己的令牌，已经在任务子页显示，暂停也不管它们。任务内启动的 `owo-git-agent mcp` 从本轮目录读取独立的限权口令，不能调用 `approve` 或 `request_git`。有任务标记或本轮路径却缺少凭据时拒绝连接，不读取全局令牌。
- **提示只说明，不催人**：在项目列表最下面，不弹窗、不发系统通知，读屏软件不主动念。要用户决定的申请例外（5.77）。项目列表收起或在窄屏上看不到时，打开列表的按钮上有一个蓝点，按钮的名称里带着这句话。
- 设置里能关掉提示，清单照样记。

### 5.75 查历史和占用空间的工具（FR-111）

工具写在 `workspace/lookups.rs`，“问 AI”和智能体用的是同一份。

| 工具 | 回答 |
| --- | --- |
| `commits` | 按说明、作者、日期、文件查提交，最近的在前，一次 50 个 |
| `show_commit` | 一个提交的全部说明、文件和改动 |
| `line_history` | 某个文件的某几行，各由哪个提交最后改动，是谁、什么时候 |
| `disk_usage` | 项目或其中一个文件夹有多大、由什么组成，哪些能重新生成 |

- **不给邮箱**：作者只有名字。说明里 `Signed-off-by: 名字 <地址>` 这类也去掉地址（`without_addresses`）。文件内容里的地址不动。
- **有上限，并写明还有多少**：一次最多 40,000 个字符，这样不会超过 Claude Code 对一次工具回答的限制（25,000 token）。提交写总数和接着看用的 `skip`；行写“第几行到第几行，共几行”；文件夹写没有列出的个数和大小；其余在末尾写显示了多少字节。
- **敏感文件和令牌**照 5.5 的规则：敏感文件的内容不给，只列名字；像令牌的内容遮盖。
- 按作者找时只比较名字：Git 比较的是 `名字 <邮箱>`，不去掉邮箱会多找出别人的提交。说明和名字都按原文找，符号没有特殊含义（`git/log.rs` 的 `literal`）。
- 日期只认 `2026-12-24` 这种写法，按 UTC 算，首尾两天都包括在内。
- **哪些能重新生成**（`Folder::made_again`）：Git 忽略的，并且名字是常见的编译结果或依赖，例如 `target`、`node_modules`。只是被忽略还不够，忽略的也可能是私人文件。它只说“通常能”，删不删由用户决定。
- 其他 worktree 只写文件夹的名字，不写完整路径。
- 看整个项目时重新统计，看里面的文件夹时用刚才的结果（5.38）。

### 5.76 技能包和工具一起装（FR-112）

- 询问装技能包的弹窗（5.49）里多一组勾选，每个智能体一项，**默认不勾**：它会改动另一个程序的设置。
- 只列出装在这台电脑上、支持接入、还没接上的，现在是 Claude Code、Codex 和 Antigravity。Claude Code 和 Codex 找不到程序就算没装；Antigravity 按 `skills/agents.rs` 的 `signs` 判断。全部接上后不再出现。
- 范围写在旁边：技能包可以只用于一个项目，工具接上后对所有项目有效。项目只允许本地模型，或者还没决定时，说明在这个项目里用不了（5.41）。
- **两件事互不影响**：先装技能包，再逐个接上，哪个失败都接着做下一个。技能包装好而有智能体没接上时，弹窗留着，只剩没做完的，可以重试。
- **Claude Code 和 Codex 不直接改它们的设置文件**：由智能体自己的命令 `mcp add`、`mcp remove` 改动名为 `owo-git-agent` 的那一个条目，别的条目不碰。它读不懂自己的设置时命令会失败，什么也不写，原因显示给用户。Antigravity 没有命令行时限选项、且桌面版可能没有 `agy`，所以由本程序用 `skills/patch.rs` 只改 `~/.gemini/config/mcp_config.json` 里的 `mcpServers.owo-git-agent` 一条（`connect/antigravity.rs`）：其余内容、顺序和格式一字不动；读不懂返回 `skill_settings_unreadable` 不写；断开后与原文一字不差（原本只有末尾空的 `mcpServers` 或原本没有文件时，与 5.11 相同）。
- 有没有接上：Claude Code 和 Codex 每次用 `mcp get` 问，Antigravity 读 `mcp_config.json` 里有没有 `mcpServers.owo-git-agent` 对象，都不另外保存。“设置 → 技能包”、“设置 → AI 服务”和“设置 → MCP”最上面用同一个 `useAgentTools`（前两处和 MCP 页都复用 `ToolsList`）。

### 5.77 智能体申请 Git 操作（FR-113）

取舍见 [ADR-0042](adr/0042-agents-ask-for-git.md)。

```
 智能体 ─ request_git ─► 暂停？允许云端？被停了？允许清单？ ─► 查密钥、预演 ─► 弹窗、提示、系统通知
                              │不行：说明原因                                │
 智能体 ◄── 结果 ── 执行 ◄── 留备份 ◄── 拿到锁，还是看过的那样？ ◄── 同意 ────┤
                                          │不是：重新预演，再问              └─ 不同意、超时、断开、暂停：什么都不做
```

- **共用的一段**在 `workspace/proposals.rs`：检查、显示、核对、执行。“问 AI”的提议也走这里。怎么问、怎么等在 `requests/deciding.rs`，钩子拦下的命令（5.126）也用它。
- **还是不是看过的那样**：和任务、“问 AI”用同一个办法，比较命令所依赖的东西（5.43 的 `basis.rs`），执行前也重新查密钥。预演按设置关掉时一样。不一样就重新预演，再问一次；无关的文件变了不算。
- **先到的算数**（`requests/queue.rs`）：同意、不同意、超时、断开、暂停在同一把锁里决定，每个申请只有一个结局。界面回答时带上 `round`，也就是第几次显示的内容；已经换过的不算。两个窗口都点了，后一个得到“已经在另一个窗口执行”（`request_agreed`）。
- **时限按墙上的钟算**（`Deadline`）：电脑睡眠时程序自己的钟会停，所以两个钟哪个先到算哪个。
- **在哪个文件夹执行**：智能体可以用 `inside` 说明，不说就是它启动时所在的文件夹。`checkout -- .` 只影响那个文件夹，弹窗里写明是哪个。
- **看不见的字符要看得见**（`domain/hidden.rs`）：命令、文件名、分支名和提交标题里改变方向的、没有形状的和控制字符，显示成 `⟨U+202E⟩` 这样。任务和“问 AI”的预演也一样。
- **等多久**（`domain/requests.rs` 的 `patience`）：智能体自己的时限减 10 秒，最多 10 分钟。Claude Code 读我们那一条里的时限，没写就按它默认的 30 分钟，所以等满 10 分钟；Codex 读它的设置，没设就按文档的 60 秒算；Antigravity 在 `/agents/tools` 里读 `timeoutSeconds`（单位秒，`0` 或没写按文档默认的 180 秒算，负数表示不限时），因还没核实它报的 MCP 名称，`patience_with` 暂按不认识的处理（60 秒）。
- **Antigravity 的时限**（`workspace/connect/antigravity.rs`，2026-12-27 核对 [官方文档](https://antigravity.google/docs/mcp)）：接上时写 `timeoutSeconds: 1800`（30 分钟，和 Claude Code 一样，给同意后的 Git 操作留时间）。旧条目没写或小于 600 秒时标为 `is_hasty`，提供“延长到 10 分钟”按钮，点了只把该条的 `timeoutSeconds` 改为 1800。界面同时提示它默认每次用工具都问，可在它的设置里放行 `mcp(owo-git-agent/*)`。
- **Codex 的时限**（`workspace/connect.rs`）：接上时把我们那一段的 `tool_timeout_sec` 设成 600，别的一个字都不动。读不懂就不写；写完用 `codex mcp get --json` 核对，读不出就恢复原文，接上仍然算成功。以前接上的不自动改，只提示并给一个按钮。
- **Claude Code 的时限**：用户可能给全部服务器设过更短的，我们看不到。所以接上时用它自己的 `claude mcp add-json`，在我们那一条里写明 `timeout`，官方说单个服务器的优先。写 30 分钟而不是 10 分钟：它算的是整个调用，用户同意以后 Git 还要时间。不接受这个写法时，用原来的 `claude mcp add` 接上。以前接上的没有这一项，同样只提示、给按钮；点了以后把原来那一条整个取出，只加上时限再放回，放不成就放回原样。设置文件（`~/.claude.json`）只读，只取我们那一条。
- **能收回**：`bridge.rs` 同时处理几条消息，收到 `notifications/cancelled` 或智能体关闭时断开那一次请求。弹窗随即关闭，并写“智能体已经不等了，什么都没做”。对方不等了却没告诉我们时认不出来，见第 9 节。外部智能体的 `/mcp` 请求断开就停（`finish_changes` 不管它），已经开始的 Git 另有任务，不会中断。
- **同时的数量**：一个对话一个，全部最多 5 个。从本程序派出去的任务没有这个工具，它们有自己的预演（5.43）。
- **弹窗**：等别的弹窗关闭才出现；焦点在“不同意”，同意按钮过一秒才能按，内容换掉后也一样。Esc 和关闭只收起弹窗，申请继续等，从项目列表下面的提示能再打开。
- **提醒什么**（`warnings`）：推送后别人会看到；强制推送和删除远程分支从这里不能撤销；丢弃改动有备份；删标签和丢储藏没有备份。
- **“不同意，别再问”**按项目和名字存在 `outside-agents.json`，直到用户在清单里放开。同名的智能体在这个项目里正在等的其他申请一起收回。
- **看得见的窗口**每 3 秒问一次有没有新的申请。藏在后台的窗口改用 `GET /agents/requests?after=`，由服务在有变化时马上回答，最长 25 秒一轮，因为浏览器会放慢后台的定时器。藏起来的浏览器标签页不问，它也发不了通知。
- **系统通知**只写智能体、哪种操作和项目，不写命令。没有窗口在看时，由服务在 8 秒后显示，点它打不开申请。
- 申请和结局记在 5.74 的清单里，每个一行，不记命令。

**智能体自己等多久**（2026-12-25 核对，Claude Code 2.1.358，Codex 0.169.0 和当天的主干）。官方文档没写的，Codex 看公开的源码，Claude Code 的源码不公开，写“没有写”。

| 问题 | Claude Code | Codex |
| --- | --- | --- |
| 默认时限 | 整个调用约 28 小时；本机的服务器 30 分钟没有回答也没有进度就中止 | 文档写 60 秒，源码是 300 秒（`DEFAULT_TOOL_TIMEOUT`） |
| 在哪里改 | 每个服务器的 `timeout`，或环境变量 `MCP_TOOL_TIMEOUT`、`CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT`，单位都是毫秒 | 每个服务器的 `tool_timeout_sec`，单位是秒 |
| 能不能按工具设 | 没有写，只有按服务器 | 不能。每个工具只能设 `approval_mode` 和 `output_token_limit` |
| 超时后发不发 `notifications/cancelled` | **没有写** | 文档没写；源码里会发，等待的一方一放弃就发 |
| 进度通知能不能延长 | 只重置“没有动静”的 30 分钟，不延长 `timeout` 和总时限 | 文档没写；源码里只记日志，不延长 |
| 另外 | 主对话里超过 2 分钟转到后台，继续等。从 `/tasks` 停掉后 Claude 收不到结果，但“服务器可能仍会做完” | 等用户填写 MCP 表单（elicitation）时，时限暂停计算 |

MCP 规范只说超时后“应当”取消那个请求，不是必须。所以不能指望对方一定告诉我们，我们自己的时限要先到：两边都在自己那一条里写明时限。

来源：

- Claude Code：[MCP](https://code.claude.com/docs/en/mcp) 的“Time limits on MCP tool calls”和“Automatic backgrounding of long tool calls”，[环境变量](https://code.claude.com/docs/en/env-vars)
- Codex 的文档：[MCP](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) 的“Other configuration options”，[配置参考](https://learn.chatgpt.com/docs/config-file/config-reference)
- Codex 的源码（0.169.0）：[默认时限](https://github.com/openai/codex/blob/rust-v0.169.0/codex-rs/codex-mcp/src/rmcp_client.rs)，[怎么计时](https://github.com/openai/codex/blob/rust-v0.169.0/codex-rs/rmcp-client/src/rmcp_client.rs)（`active_time_timeout`），[取消](https://github.com/openai/codex/blob/rust-v0.169.0/codex-rs/rmcp-client/src/request_cancellation.rs)，[进度](https://github.com/openai/codex/blob/rust-v0.169.0/codex-rs/rmcp-client/src/logging_client_handler.rs)（`on_progress`）
- MCP 规范 2026-07-28：[取消和时限](https://modelcontextprotocol.io/specification/2026-07-28/basic/utilities/cancellation)

### 5.100 改动和关联图里的文件夹（FR-137、FR-138）

**“改动”页**

- **一个切换管两处**：`features/files/ChangeLists.tsx` 画出“未暂存”和“已暂存”，两套界面只给“全部暂存”那个按钮和周围的排列。视图存在 `owo-changes-view`，和提交历史的 `owo-files-view` 分开：看历史和准备提交是两回事。
- **收起了什么按项目记**：分类在 `owo-changes-parts:<项目>`，文件夹在 `owo-changes-folders:<项目>:<分类>`，都由 `lib/folds.ts` 的 `useFolds` 读写，Wiki 的目录也用它。浏览器没有空间时，只在这一页打开期间有效。
- **收起的不会自己展开**：里面只剩一个子文件夹时，两层会合成一行，行的路径随之变成里面那个。所以外层收起就算里层也收起（`openFolders`），展开时连同外层一起改。
- **收起时看得出里面有什么**：选中的文件由收起的文件夹代表（`rowFor`），整个分类收起时是标题。有冲突的文件列在“冲突”里，不在这两处；所以“未暂存”的标题一直写着冲突的个数，文件夹写着离自己最近的那几个（`countAt`）。
- **对整个文件夹操作**：行尾的按钮暂存或取消暂存，放弃在右键菜单里。放弃和单个文件走同一个 `discard`，先问，并列出文件。里面有子模块时，先处理文件，再打开子模块自己的窗口。
- **键盘**：Tab 只到当前行和它的按钮，不用走过几百行。暂存一个文件后它的行消失，焦点移到接替它的那一行，页面不滚动。
- **提交区**：玻璃界面的本来就浮在下面。经典界面宽的时候只有列表滚动；760px 以下整页滚动，提交区贴在下边，窗口矮于 700px 时不贴，免得挡住列表。
- **几百个文件**：只排版和绘制看得见的行（`content-visibility`），切换视图的时间大约减半。一次最多画 500 行，和以前一样。
- **别处的文件列表**：任务的改动换成了同一个部件。没有换的：冲突的列表（每行是冲突的种类和进度，不是改动），预演的图（文件要在图上移动，最多画几个），储藏（只有名称，不列文件）。

**关联图**

- **合到哪一层**由 `lib/sharedFolders.ts` 算：自己直接有两个以上文件的文件夹各占一格；超过 8 格时，从最深的开始往上合。只有一个文件的文件夹不算，直接写文件。中间没有分叉的几层写成一行。
- **8 格**是量出来的：每格约 55px，在 1360 × 860 的窗口里正好不用滚动。
- **不跳动**：展开过的文件夹一直有自己的一格，不会因为别处多了文件而并进上一层。
- **线**接到看得见的那一格：收起时接到文件夹，每个对话一条；展开时接到里面的文件和文件夹（`endsOf`）。
- **撞车的藏不住**：收起的文件夹标橙，写个数，并列出最多 3 个。展开很大的文件夹时先画 20 个，撞车的和展开的优先，其余在窗口里。
- **窗口**（`SharedFiles.tsx`）列出文件夹里全部有关的文件和改它的对话。点一个：还没提交就到“改动”里看，已经提交就看它的历史（`useShowChange`）。
- 思维导图、神经元图和“有关的对话”不列文件：依据里最多写几个名字，其余写个数，所以不用收起。

### 5.101 派任务时选模型和档位（FR-139、FR-140）

**事实**（2026-12-25 核对；Claude Code 2.1.358，Codex 0.169.0。只看了文档、`--help` 和 `codex app-server generate-json-schema` 生成的契约，没有用真实账号跑过任务）

| | Claude Code | Codex |
| --- | --- | --- |
| 启动时 | `--model`、`--effort` | `thread/start` 的 `model`、`config.model_reasoning_effort` |
| 接着说 | 每次都是新进程，带 `--resume` 和同样两个参数。**不带 `--model` 时用这段对话保存的模型**；没说档位会保留 | `thread/resume`，同样两项。**不带时两项都用对话里保存的** |
| 谁优先 | 档位：环境变量 `CLAUDE_CODE_EFFORT_LEVEL` 盖过 `--effort`，`auto` 和 `unset` 表示不指定 | 设置里的 `model_reasoning_effort` 对每个没写档位的模型都算数 |
| 有哪些模型 | `initialize` 的回答里的 `models`：`value`、`resolvedModel`、`displayName`、`supportedEffortLevels` | `model/list`：`model`、`displayName`、`supportedReasoningEfforts`、`defaultReasoningEffort`、`isDefault`，分页 |
| 档位 | `low`、`medium`、`high`、`xhigh`、`max`，看模型；不支持的会自己降到低一级 | 由每个模型说明，是任意的词 |
| 自己的默认 | 环境变量 `ANTHROPIC_MODEL`、设置里的 `model`，都没有就是列表里的 `default`。默认档位只在有上面那个环境变量时知道，否则写“默认（由 Claude Code 决定）” | `config/read` 的 `model`、`model_reasoning_effort`，都没有就是 `isDefault` 的那个 |
| 实际用的 | 第一条消息和每次回答里的 `model` | `thread/start` 的回答；`model/rerouted` 说换了 |
| 用不了 | 不存在：回答里 `error` 是 `model_not_found`。**组织不允许：只警告一句，换成默认的接着做** | `codexErrorInfo` 是 `modelNotFound`，或 `badRequest`，文字里有模型名 |

来源：Claude Code 的[模型配置](https://code.claude.com/docs/en/model-config)、[Agent SDK 参考](https://code.claude.com/docs/en/agent-sdk/typescript)、[错误](https://code.claude.com/docs/en/errors)；Codex 的 [app-server](https://learn.chatgpt.com/docs/app-server)。

**规则**

- 模型和档位是一个整体（`AgentModel`），因为每个模型的档位不同。三层各存一份或者不存：这一次（`NewTask.model`）、项目（`RepoEntry.agent_models`）、全局（`Settings.agent_models`），近的整个盖住远的（`decide`）。存了但两项都空，意思是“就用智能体自己的默认”，和没存不同。以后的智能体团队用同一份设置。
- **看到的就是用的**：派任务时带上表单显示的默认（`NewTask.seen_model`）。和现在算出来的不同，就返回 `agent_model_changed`，页面换成现在的，不开始。只在没有给这次单独选时比较。
- 改其中一个智能体的模型时，先读最新的设置再合并（`lib/newest.ts`、`withModel`），不带上别的窗口刚改过的另一个。
- 开始时定下来，写进任务；以后改设置不影响它。接着说沿用同一个，用户可以换（`PUT …/model`，只在任务没在运行时），并写明会多用额度：换模型后已有的缓存作废。
- 接着说时换回智能体的默认，要写出它的名字才有用，否则两家都悄悄沿用上一个（`agents::needs_names`、`by_name`）。名字问不出来就返回 `agent_default_unknown`，什么都不发；表单上也不给这一项，只写沿用原来的。
- 给 Claude Code 选了档位时，也为这个进程设好 `CLAUDE_CODE_EFFORT_LEVEL`，否则用户环境里的值会盖过它。已知的限制：写在它自己设置文件 `env` 里的同名变量仍可能更优先，没有用真实账号试过。
- 列表由程序问智能体，不写死，记住 10 分钟。Claude Code 在数据文件夹里启动，不带项目的设置和用户的 MCP 服务器；`initialize` 不会向模型发送任何内容。问不到时照样能自己填名称；**失败不记住**，下次再问，“重新查询”额度时也重新问。
- **还没允许智能体的项目也列出模型**（所有者 2026-12-27 定）：以前要先允许才去问，所以第一次派任务的人只看到一行“自己的默认”。现在页面不带项目去问（和设置页一样在数据文件夹里启动，不读项目），清单相同；项目可能另有默认，所以写“默认（通常是 Opus 5.6）”，允许以后再写准。只允许本地模型的项目不问。带着项目来问的，没有许可时接口照旧返回 `agent_consent_needed` 或 `ai_local_only`。
- 清单里只写显示名，例如“Opus 5.6”；短名称现在指哪个，选中以后写在下面。任务子页里“换个模型”展开后才问，只是看看不会启动什么。
- 名称会成为命令的参数，所以只收字母、数字和少数符号，并且不能以 `-` 开头，否则 `--dangerously-skip-permissions` 也能当成模型名。保存设置和派任务时都查，不行返回 `agent_model_invalid`。选了“自己填”却没填，名称是空的，和没选不同：不能开始，也不能保存。
- **不悄悄换**：Claude Code 开始时报的模型和选的不同（`was_replaced`），就在它工作之前结束，返回 `agent_model_refused`，写明从哪个换成了哪个。只有两边都是 Claude 的名称才能比；网关和云平台的名称分不出来，不拦。做到一半换的（繁忙时用户自己设的后备、OpenAI 改派）不打断，任务子页写明实际用的和选的。

### 5.102 套餐和 credits（FR-141）

**事实**（2026-12-25 核对，同上；来源另有 [Claude Code 的费用](https://code.claude.com/docs/en/costs)、[ChatGPT 的费率](https://help.openai.com/en/articles/12642688-chatgpt-rate-card)）

| | Claude Code | Codex |
| --- | --- | --- |
| 套餐 | `claude auth status --json` 的 `subscriptionType`，例如 `max`。官方文档没有列出这个命令的字段，名称来自 Agent SDK 的 `AccountInfo` 和公开的问题报告。没有找到能分清 5x 和 20x 的字段，所以只写 Max | `account/read` 的 `planType` |
| credits | `usage_report` 的 `extra_usage`：`is_enabled`、`used_credits`、`monthly_limit`（最小的货币单位）、`currency`。只说用了多少，不说余额。`monthly_limit` 为空不等于没有上限；用到了上限就付不了，当作没有 | `account/rateLimits/read` 的 `credits`：`hasCredits`、`unlimited`、`balance`。**余额是 credits 的个数，不是钱**：OpenAI 写明它没有现金价值，价格因人而异 |
| 现在是谁在付 | `rate_limit_event` 的 `isUsingOverage`、`overageInUse`。官方文档没有写这两个字段 | 额度更新里窗口用到 100%，并且有 credits |

**规则**

- credits 只在现在能用时显示。Codex 写“还剩多少”，Claude Code 写“已用多少、上限多少”；说不出来的写“不清楚”，不写 0。
- 套餐快用完时写明接下来会怎样：有 credits 写“用完后开始扣 credits”，没有就写几点恢复。
- 用 credits 付的用量记为 `Paid::Credits`，按 API 价格算（Claude Code 用它给的 `costUSD`，Codex 用官方价格表），和套餐内的分开列。实际扣多少由提供商决定，界面写明这是估算。
- **分不清就是未知**（`plan::Payer`）：两次数字之间从套餐换成了 credits，没人说明是哪个请求，所以那一段未知。Claude Code 一轮才给一次数字，未知的是整整一轮；Codex 是一个请求。任务开始时参考上次查到的额度，但只有智能体自己这次也说了才算 credits。
- **没提到不等于没有**：Codex 工作时只发变了的部分，契约里写明缺的保持不变。所以缺少 `credits` 时用上次知道的（`limits::Known`）；从来不知道，套餐又用完了，这一段就是未知，不记成 0。
- Codex 写明不能只凭百分比变小就认为套餐恢复了，所以用过 credits 之后，同一个进程里不再记成套餐，而是未知；下一轮重新判断。

已知的限制：智能体的费用还没有提醒，现在的“花费提醒”只管“AI 服务”里的密钥（`docs/TODO.md`）。

### 5.103 获取、拉取、推送进行到哪了（FR-142）

由来和取舍见[方案](plans/2026-12-25-transfer-progress.md)。首次推送到 GitHub、推送标签、首次下载 Wiki 和更新子模块都用这张卡片。

**数字从哪来**：联网的命令带 `--progress`，`git/live.rs` 边跑边读，`domain/transfer.rs` 把一行认成“哪一步、第几个、共几个、字节、速度”。

- 数字不混进错误原文，别的话原样留下，`classify` 和 `refused_by_github` 照旧能认。
- 本机说的只认已知的标题（Git 和 Git LFS 的）：项目自己的检查也会数数，例如 `Coverage: 72% (720/1000)`，那是失败的原因，要留在错误原文里。
- `remote:` 后面的话跟随服务器的语言，只认数字的格式。Git 数完一项时后面总有一个词（`, done.`），没有的就是别人写的话。
- 行尾的 `\r\n` 算一个。服务器说的 `a\r\n` 会被 Git 拆成 `remote: a\r` 和 `remote: ` 两行，也一样处理。
- 数对象（`Counting objects`）只写在做什么，不填进度，否则“整理”会满两次。服务器说别的语言时认不出来，仍会满两次。
- 推送不带 `--quiet`，否则服务器那一步不说话。获取带 `--quiet` 时没有下载的数字，所以也不带；这时 Git 会列出分支表，里面的 `[rejected]` 会被认成“推送被拒绝”，判断原因前先去掉这张表。
- 获取逐个远程做（`git/fetch.rs`），因为 `fetch --all` 不说进度。照旧跳过 `skipFetchAll` 和 `skipDefaultUpdate` 的。一个失败时其余的继续；结果只说第一个出事的：已传多少只算那个远程，已经获取好的写明会保留。
- 点出来的获取加 `fetch.unpackLimit=1`，否则少于 100 个对象时下载没有数字。代价是多一个打包文件，Git 会自己合并。
- 推送的总大小是上限：当前分支里远程还没有的对象在本机占多少（`git/outgoing.rs`）。和推送同时算，谁也不等；3 秒算不完就不写。推送到一个地址（不是登记过的远程）时不知道那边有什么，也不写。
- `branch.<名称>.pushRemote` 和 `remote.pushDefault` 可以直接写地址，里面可能有密码。`Git::push_goal` 给出的都去掉了密码，因为它会显示出来。

**时限**：点出来的从最后一次有动静算起，10 分钟。自动获取连同所有远程总共 2 分钟，还在传也停：没有人看得见它，也停不了它，而推送要等它让出远程。不说进度的命令（例如 `ls-remote`）和以前一样是总时间。不联网的命令仍是总共 10 分钟。

**结束**：Git 把数据交给 `ssh`、`pack-objects`、`git-remote-https` 去传。只结束 `git`，它们会接着传，“超时”的推送几秒后照样送到。所以联网的命令自己一组，超时、停止、没人再等和程序退出时整组结束（`engine/tree.rs`，和排队共用，见 5.88）：先请它们结束，8 秒后强行。Windows 只能用 `taskkill` 强行结束，可能留下临时文件。

- 代价：自己一组的程序不能在终端里提问。自己设了 `core.sshCommand`、又在终端里直接运行 `serve` 的人，`ssh` 问不了口令，要用 ssh-agent。

**中断的推送**（`git/delivery.rs`，所有推送都走这里，也包括标签和智能体申请的）：再演练一次同样的推送，已经没有要送的就是送到了。

| 中断时 | 做什么 | 结果 |
| --- | --- | --- |
| 还没开始传 | 不问，肯定没有 | 已停止，或超时 |
| 传了一部分 | 问一次，问不通也一样：缺一块，服务器就不会收下 | 没有送到 |
| 都传完了 | 每 3 秒问一次，最多 30 秒。“没有”不算数，服务器可能还在检查 | 已经送到，或 `push_unconfirmed` |

连接自己断了时，Git 以错误结束，那时它的话已经全部读完：

- 都传完了才问，和上面一样，服务器可能已经收下，只是回答丢了。只传了一部分就肯定没有送到，不用问，断网的人不必多等。
- 表里有 `[rejected]` 或 `[remote rejected]` 就是服务器已经回答，不问。走 HTTP 断开时也有表，写的是 `[remote failure]`。
- `RPC failed; HTTP 413` 这类带状态码的是服务器的回答，例如一次传得太多，再推一次还是一样，所以不算断线。502 和 504 除外：那是中间的服务器等不到后面的回答。

已经送到的算成功，并补上 Git 来不及记的：远程分支的位置，第一次推送时还有跟随关系。

推送标签时，对象可能已经在服务器上，Git 只送出标签，也可能一句进度都没有。此时连接中断后仍要问服务器；已经送到的批次会保留。

**记录**（`engine/transfer.rs`、`workspace/transfers.rs`）：只放内存，结束后留 1 分钟。`Git` 带着它时，每条命令开始前先看用户有没有停，联网的命令向它报告。

- 拉取开始更新文件后不能停。`settle` 和 `stop` 用同一把锁，只有一个会成功。
- 预演也有记录，因为拉取真正的下载发生在预演里；顺利结束就去掉，接着是确认的弹窗。
- 项目里有 `pre-push`（文件，或者新版 Git 的 `hook.<名称>.event`）时，从连接开始就写“正在运行推送前的检查”，因为从外面分不出连接和检查。这一步多久没有声音都不变橙。Git LFS 也在这一步上传；没有终端时它不说进度，所以设了 `GIT_LFS_FORCE_PROGRESS=1`（用户自己设过就不动），这样也有动静，不会满 10 分钟被停掉。
- 自动获取没有记录。用户停掉的获取不算项目出错，侧边栏不标。
- 新建仓库后的推送可以停止。GitHub 上建好的仓库、本机登记的远程和本机的提交都会保留。
- Wiki 先下到临时目录。安装到正式位置之前可以停止，临时内容会清除；开始安装后会继续完成。
- 子模块按确认的顺序逐个更新，显示“第 2 个，共 5 个”。一条 Git 命令可能同时下载和更新文件，所以整批没有停止按钮；其中一项失败时，继续处理后面的。
- 日志里只有命令的名称和用时，没有地址、文件名和 Git 的原话。
- 编号从启动时的毫秒数接着数，程序重开也不重复：页面靠它记住哪些结果已经说过。

**页面来问**（`logic/transfers.tsx`）：自己点了操作，或者有东西在传，就每 0.5 秒问一次 `GET /transfers`；窗口不在前面时不问，等用户回答弹窗时也不问。内容没变就不更新页面。别的窗口开始的，靠项目列表里的 `transferring` 发现，最多晚 20 秒。

- 获取、拉取、推送一律用 `useFetchOf`、`useFetchEach`、`usePullOf`、`usePushOf`，它们经过 `watch`：自己等着的操作由自己说结果，不会出两条。没有人等的（别的窗口点的、窗口关掉过）由记录说，说过的编号记在本机的 `owo-transfers-told`。
- 新建并推送、推送标签、首次下载 Wiki、更新子模块也经过 `watch`，沿用各自的结果提示。标签推送的预演也能看进度。
- 连接断了、超时、停止和“不知道送到没有”由 `transferWords.ts` 的 `trouble` 说明，其他错误照旧。停止是用户要的，用中性的提示，不标红。

**卡片**（`features/transfer/`，两套界面共用，外框用各自提示的样子）：

- 满 1 秒才出现，否则一闪而过。放在消息中间：排在它出现之前的消息下面、之后的上面，所以新消息不会把“停止”按钮推走。
- 有弹窗时隐藏右上角的进度卡片。批量同步标签和更新子模块的窗口会留在屏幕上，因此它们在窗内显示这张卡片，结果提示照常出现。
- 分四段：推送是准备、整理、上传、服务器处理，获取和拉取是连接、整理、下载、收尾。每段只按 Git 给的个数填，没有总数就不填，也不写百分比。
- 总大小是上限，写“最多约”；传的比它多了，就不再写总数和剩余时间。
- 30 秒没有动静，只有连接、上传、下载变橙。整理、服务器处理和推送前的检查不变，只写要久一点，因为全程本机也有过 48 秒没有一句话。
- 获取、拉取、推送可以缩小到工具栏按钮，上面只剩一圈和已传的大小。右上角的卡片可以关掉，下次操作时会重新显示。几项一起传时合成一张清单，按操作编号选。缩小、关掉和按钮上的一圈按项目和操作分开。
- 自己出现时不抢焦点，从按钮打开时焦点移进卡片，关掉时回到按钮。读屏软件只听到换了哪一步，听不到数字。

### 5.107 一行和它的卡片（FR-148）

文件里一行的卡片，编号由“文件路径 + 那一行的文字”算出，方框不算，**标记算**。所以只打勾没事，把 `修登录` 改成 `[WIP] 修登录` 就是另一个编号。算法不能改：看板是按这些编号存的，改了以后以前的卡片都认不出（ADR-0033）。

`Board::recognise`（`same.rs`、`same/group.rs`）在合并之前把卡片的编号换成那一行现在的：

1. 按“同一个文件、去掉标记以后文字相同”分组。文字用规则读出的标题和说明，不用用户改过的；用户改过标题的卡片，原来的文字记在 `CardMore.given`，和对话的卡片一样（5.57）。
2. 整行一字不差的先配，挪到哪里都认得：`[api] 测试` 和 `[ui] 测试` 换了位置，各自的东西跟着自己的行。同样的行有好几条时，卡片和行一样多就看原来的位置，否则有用户东西的先留。旧数据里没有那一行的原文，用编号配。
3. 再配只有方框变了的，最后剩下的一样多时按先后配。两行都是 `测试`，第一行改成 `[WIP] 测试` 后，第二行会得到第一行原来的编号，按先后才分得出。剩下的数目对不上就不配。
4. 配出来的和先后不一致，或者数目对不上，这一组的旧编号都记为“说不准”。
5. 早就勾上、合成一张的旧事（5.54）上面没有用户的东西。勾上的行没有变多时，它们不是没做完的卡片的位置；变多了，多出来的那几行才是，取离卡片原来位置最近的。自己有卡片的勾先留着自己那一行。
6. **换分支时更严**：两边都只有一行，才当成同一行；多于一行就只配一字不差的，而且这样的行两边要一样多，这个分支上也没有等着回来的；勾上的只在两边都只有一条时才配。别的都留给原来的分支（5.59），否则换过去再换回来，东西会落到别的行或旧事上。
7. 没配到的卡片，编号可能已经是另一行的：在别的分支上的先记进 `away`；就在这个分支上的，由拿到编号的那张卡片接过去。
8. **不知道上次在哪个分支时**（`same/older.rs` 的测试）：旧版本的看板没有记，变基进行到一半时也没有分支。这不等于在别的分支，所以不收进 `away`：
   - 编号还在的卡片留在原处，更新后第一次读取，看板和以前一样。
   - 变基的冲突里，两边是同一句话的两行；之后只剩一行时，另一行上用户的东西由它接过去，它自己已经有东西就不混在一起。
   - 旧数据不知道标题是不是用户改的。要记进 `away` 时，连标题一起留着，回来时按编号认。

- **跟着走的**：标签、重要程度、指定的对话、改过的标题和说明、AI 建议的理由。以后凡是按编号记东西，都要加进 `Board::renumber`，移动卡片（`Board::settle`）也用它。
- **两张不会同一个编号**：`**导出**：说明` 和 `[WIP] 导出：说明` 去掉标记后是同一个编号。新编号还在另一张没换编号的卡片上时，那一行已经没有了：去掉那张，用户加在上面的东西并过来。
- **栏目听那一行的**：标记换了栏目，卡片就过去，和打勾时一样；没换栏目，用户放的位置和手动排的顺序都不变。
- **写文件不靠上面这些**：配对是推测，记在看板里的东西跟错了还能改，写错一行就是改了别人的文件。所以卡片带着读到的那一行（`SeenLine`，`lines.rs`）：整个文件的指纹、行号、原文，和那时有没有别的行写着同样的字。勾选、撤销、写标签都把它带回来，由 `SeenLine::find_in` 决定：
  - 文件没变，就是那个行号。
  - 文件变了，那时和现在都只有这一行写着这些字，并且原文一字不差，才是它。写着同样的字包括标记不同的：`[WIP] 测试` 和 `测试` 改成 `[x] 测试` 和 `[WIP] 测试` 以后，第二行的原文和以前的第一行一样，却不是它。
  - 其他情况返回 `file_changed`，不写，看板重新读取。卡片编号、`numbering` 和 `recognise` 都不参与。
  - “撤销”用写完那一刻的一行。移到待办文件带的是预览时文件的指纹（`TaskPlan.seen`），变了就不写。
  - 找到行以后、写入之前，再比一次整个文件（`Git::edit_unchanged`），不只比那一行。
  - 开着的窗口也一样（`lib/numbering.ts` 的 `heldCard`）：文件变了，而那时或现在不止一行写着这些字，窗口就写明分不清，不会自己换到新的行号。
  - **分不出来的一种**：原来那一行被删掉或改成了别的字，同时别处新写了一模一样的一行，而且前后都只有这一行写着这些字。在文件里，这和挪了位置没有区别，所以算挪了位置，会写进新的那一行。
- **写进新的一行**：下面有同样文字的行时，新的一行会拿走它的编号，所以先用 `writing::moved` 换编号，再放新卡片，最后用 `Board::follow_lines` 记下每张卡片现在的行号，否则下次读取按先后配对时会配错。
- **换分支**：两个分支上同一行的标记不同，来回切换仍是同一张。那一行在另一个分支上没有时，见 5.59。
- **旧窗口**（`numbering.rs`）：改看板上的东西仍用卡片编号。看板已经被另一次读取更新过，而窗口拿的还是更早的编号，所以看板记着换过几次编号（`BoardMore.numbering`）和最近一次的对照，请求都带上自己看到的数（请求头 `X-Board-Numbering`）。差一次，按对照换成现在的编号；差得更多，或对照里写着说不准，就返回 `file_changed`，什么也不改。没带数时，同样文字的行不止一行也不改。
  - 只在有卡片换了编号或说不准时加一，重新读取不加。
  - 引擎里只有一处：`cards.rs` 的 `find_card`、`id_now`。以后凡是按编号点名卡片的，都从这里过。
  - 不是文件里一行的卡片（自己记的、来自对话的、整份计划），编号从不给别人，差几次都认。例外只有一种：旧看板里同一个对话的几张卡片合成一张（5.122），去掉的编号在对照里指向留下的那张，差一次时照它换。
  - 界面里每张卡片带着自己的数，请求都从 `logic/cardRequests.ts` 发出，写文件的从 `logic/cardLines.ts`；被拒绝后看板自动重新读取。开着的窗口用 `useHeldCard`：编号对不上时，文字只有一行的按那一行接着用；找不到了就不能保存，写着原因，输入的字还在，可以复制。
- **存到一半停下**（`rest.rs`、`workspace/board/files.rs`）：第二个文件先写，里面记着它属于哪一份第一个文件（指纹 `first`），并把自己上一次的内容整个留着，只留一次（`before`）。读取时指纹对得上就用新的；对不上、却和 `before` 的对得上，说明第一个文件没写成，用上一次的，等于这次没有保存过。两个都对不上是旧版本写过第一个文件，按卡片编号合起来。
- **会丢或跟错，并且不提示的**：在当前分支上读到那一行不见了，就当作删掉了，用户加的东西跟着去掉，所以储藏改动、读取一次、再取回来，东西不会回来；同一组里几行同时改了标记又换了先后，按先后猜，可能跟到另一行。
- 文字也改了的，算另一件事。

**文件改了名**（FR-178，`renamed.rs`）：编号里有文件的路径，所以 `TODO.md` 移到 `docs/TODO.md` 以后每个编号都变。读取时先认文件，再用上面同一套规则认行：

1. **什么算改名**（`Board::find_renamed`）：有卡片的文件从硬盘上不见了，而一个上次读取时还没有的文件说的是同样的话。
   - 清单：整个文件一字不差，或者两边较短的那份至少一半的行在另一份里（不看标记和方框）。所以移的时候可以顺手勾掉、加几行或清理一批。
   - 计划：一张卡片代表整个文件，所以更严：一字不差，或者没做完的步骤至少一半相同，按较长的那份算。只有标题相同不算。
   - 有几个新文件都像时取最像的，一样像就不算。两份旧清单并成一份，两份的卡片都跟过去。
   - 旧文件还在硬盘上就不算，被 Git 忽略了也一样。只改大小写时，不分大小写的系统上旧名称也还打得开，所以看两个名称是不是同一个文件（`is_gone`）。
2. `Board::follow_files` 记下“旧名称 → 新名称”，`recognise` 分组时把旧路径当成新路径，其余不变：没配到的卡片仍然带着旧路径，换了分支的照旧记进 `away`。整份计划和“以前做完的”那张卡片，编号直接由新路径算出。
3. **照样读**：原来读的文件移到平时不读的地方（`web/TODO.md`、`docs/plans/` 里），新位置记成“用户选了读”。用户关掉过的位置不动。
4. **两个分支上名称不同**：来回切换就是来回改名，卡片一直是那些；只在一边有的行照旧记进 `away`，写的是那边的文件名。
5. **别的分支上等着的任务**只记着指纹，不知道原文，所以由现在的行用旧名称算一遍指纹来认。为此旧名称留在 `beyond.json` 的 `renamed` 里，到没有任务用得上为止：主干上改了名，之后合并进来的行也认得出。

认不出、东西会丢的：移动分成两步，中间读取过一次（先复制，看板读到两份，再删旧的），因为那时新文件已经不是新的；移到不叫 `TODO`、`PLAN` 这类名称的文件；被 Git 忽略的文件改了名，因为没有人列出它。

### 5.116 工位的立体版：一间办公室（FR-161）

和平面版是同一份数据、同样的字和编号，换掉的只是画的那一层。为什么用 three.js，见 [ADR-0064](adr/0064-three-js-for-the-office.md)。

```
 lib/desks 的 lookAt、events ─► logic/crews（哪几队有办公区、谁坐哪）
                                   │ 一份 Cast：此刻的样子
 lib/floor（普通计算，有单元测试） ◄── features/desks/solid/stage.ts ─► three.js 的画布
   office 平面图   ways 走廊       │
   comings 人在哪  moves 信和积木   └─► 名牌：页面上的按钮，跟着桌子移动
   camera 从哪看   plates 名牌能放哪   places 选哪一处
```

- **画面由时刻算出来**（ADR-0054）。人在门口、在路上还是坐着，只有一个答案：`comings.ts` 的 `placeOf`。所以拖动和回放一天，看得到大家陆续来上班。以后多一个去处，就多一个走廊上的点和一种答案。
- **平面图**（`office.ts`）：一队时整间办公室都是它的；两队并排；三四队两行两列，列宽和行深按里面最大的队算，人多的队地面就大。每队带队的加 6 个人，其余收进“另外几个对话”。再多的队，和一小时没有动静的队，是靠墙的小房间，写着人数和各种状态有几个；点开就给它一个办公区，满 4 个时换掉最久没动静的。不归任何一队的（“独立对话”）坐在单独的桌子。留着一块空地给以后用（`spare`）。
- **位子给了就不挪**：`seated` 对每个办公区各算一次，办公区自己也是（`teams.ts`）。
- **来上班**：打开页面时已经在的直接坐着。之后新来的约 2 秒走到位子，灯和屏幕再亮；几个一起来就排着进，都在 5 秒内。新的一队先铺开地面。让出位子的从门口离开。真实的往来按收到的时刻播放，每件约 1 到 3 秒，不占记录里的时间。刚派出来的人自己带着活走进来，不再另外飞一封信给空椅子。
- **小人**是一个接口（`figures/figure.ts`）：场景只叫它坐、走、挥手，不问是哪一种。表情是几个数（`mood.ts`），不是图片。形象是自己画的，不用官方标志。
- **名牌是页面上的按钮**，不画进画布，所以 Tab、读屏软件和放大的字照常。画里才看得出来的，例如第几步，名牌里另写一份给读屏软件。**只有一条规则：名字不盖住别的名字、角上的字、任何人和别人的桌子**（盖住别人的桌子，会看成是那个人的名字）。先放头顶，再试旁边、桌子前面和更高处；一处都没有时，就收成自己桌边的一个小标记（`data-small`）：画着状态，等你决定的写编号。指上去或用 Tab 走到时展开。放不下所有人时，先留住等你决定的，再留带队的，最后才是办公区的牌子，因为它和带队的同名。收起的名字要多出一点空位才展开；转动时只收起、不展开，停下来再展开；上一次的位置留着，除非别处明显更好，所以排一两次就停住（`plates.test` 检查）。不要给某一种情况单独加规则：排法在 `places.ts`，能放的位置在 `plates.ts`。只有一队并且宽 1000 以上，或走近一队时，名牌有第二行“正在做什么”；几队同时在画面里时只写名字和状态，指上去再显示。`plates.test` 对六种队数、各种宽度和方向逐个检查这条规则。
- **人多时只写状态**（`lib/seats.ts` 的 `isBrief`，所有者 2026-12-27）：画面里超过 5 个人，每个人的名牌平时只剩“✓ 做完了”这样的状态标签，带队的也一样；“等你回答 · 未确认”太宽，会盖住旁边的人，平时写短的，读屏软件照样念全文；指上去或用 Tab 走到时展开成整块，点一下开小卡片。等你决定的仍然带编号。走近一队时按那一队的人数算，所以人少的队走近就能看到在做什么。以前 11 个人有 11 块两行的名牌，把桌子和人都挡住了。这只是名牌平时的大小不同，排位的规则没有变。平面版超过 5 张时，每张只留一行：名字和状态；带队的那张保持完整，因为总进度在上面。
- **牌子只在有几队时出现**：只有一队时，不归它的人就坐在后排，不用再写。以前写着“单独干活 还有 1 个”，看不懂是什么，而“还有 1 个”在下面的清单里已经算过，所以牌子上也不再写个数。
- **名牌多宽由内容决定**：状态的标签永远完整，名字先让，最少留 48px。不要给名牌写死能放下最长标签的宽度：标签多宽要看字体，写死的数改大过两次，换一种宽字体又放不下。
- **画布里没有项目和对话的文字**，只有程序名。
- **操作**：拖动或方向键转，加减号缩放，0 看全部；滚轮照常滚动页面，按住 Ctrl 或点过画面以后才缩放；手指上下滑是滚动页面，左右滑是转，两根手指转动和缩放。手指没法先指一下，所以名字还有没显示的内容时，第一次点只显示，第二次才打开（`fold.ts`）。点牌子走近那一队，再点一次回来。点小人等于点名牌，只有一处判断点中了谁（`plates.ts` 的 `hitAt`）。
- **焦点不丢，也不会停在看不见的地方**：Tab 先到画面，再逐队走，每队先是牌子，再是人，一队是一个有名字的组。走到画面外的名字时，自动看全部；打开一间小房间后，焦点到新办公区的牌子；立体版自己换成平面版时，焦点到“立体／平面”那里，原因由一直在页面上的 `role="status"` 读出来。
- **颜色**只来自变量 `--m-*` 和角色色，两套界面、深浅、高对比度各有一组，换主题时重读。灯光的强度让朝上的面正好是变量的颜色。
- **省电**（`clockwork.ts`）：小动作每秒 30 次，转动和走动时跟满；没有东西在动、看不见、停在过去的某一刻或关掉动效时，一次都不画。一分钟没人碰，小动作也停。
- **画得省**：同一种形状和材质一次交给显卡（`stock.ts`）。4 队 20 人约 75 次绘制（含影子）、11 万个三角形；上限是 150 次和 15 万，由 `desks-solid.spec` 检查。
- **自动换平面版**（`solid.ts` 的 `viewOf`），旁边写一句原因：

  | 原因 | 还能选立体吗 |
  | --- | --- |
  | 不到 800 宽；没有显卡加速 | 不能 |
  | 动效关着；转动时太慢（中间值超过 55 毫秒一张，越慢越早说，最少看 5 张） | 能，选了就听用户的 |
  | 显卡中断；没有加载成 | 能，选了就再试一次 |

- 没有显卡加速是这样看的：要一个“太慢就不要”的画布，再看显卡名称是不是用处理器画的。程序里没有绕过它的开关；测试从浏览器那边借一块“显卡”（`e2e/graphics.ts`）。

### 5.117 侧边栏里的灯（FR-163）

状态来自 5.106 的 `GET /agents/lamps`，这里只管画。像机场航班牌上“正在登机”的灯：一眼看出哪个项目里有人在干活。

| 地方 | 在做 | 等你决定、额度用完 |
| --- | --- | --- |
| 项目那一行 | 图标正下方两盏小灯轮流亮 | 图标右下角的橙色问号、灰色时钟，没有灯 |
| 经典界面收成窄条 | 图标正下方一盏，像呼吸一样变亮再变暗 | 同上 |
| 玻璃界面收起后，和两套界面的窄屏 | 展开按钮上一盏，悬停列出是哪几个项目，最多 8 个 | 按钮右下角的标记，盖过灯 |
| 折叠的分组 | 标题上两盏灯，加项目的个数 | 换成标记，个数是等你的项目数 |

- **位置**：灯在原来空着的地方，不占行，也不挤动名字、分支和改动个数。它是盖在那一行上面的另一个按钮，因为按钮里不能再放按钮。两套界面的图标都是 24px、上下居中、离左边 12px，所以样式只有一份（`features/lamps/lamps.css`）；改图标的大小或位置时一起改。收成窄条时图标旁边没有别的地方可点，所以一行高 46px，加上行距 2px 正好上面 24px 点项目、下面 24px 点灯，哪一个都不小于 24px。
- **一个节拍**（`lib/beat.ts`）：每 1.5 秒在 `<html>` 上换一次 `data-beat`，所有的灯都跟着它，后亮的也对得上。两盏灯每拍换一次，0.3 秒分 4 小步；一盏灯一拍变亮、一拍变暗，正好 3 秒，像呼吸。每次变化 0.9 秒，分 9 小步，然后停住等下一拍：这么小的一点看不出台阶，每拍只画 9 次，其余时间浏览器没有事做。没有给每盏灯一个不停的动画：那样每秒要画 60 次，各走各的节拍。
- **停下来**：没有灯亮着、窗口最小化或切到别的标签页、关掉动效、关掉“小灯闪动”，都没有节拍。没有节拍时灯一直亮着，分支后面写“在做”。窗口只是没有焦点、但还看得见时照常走，因为看着它干活时，焦点多半在终端里。
- **“小灯闪动”的开关**存在浏览器里（`owo-lamps`），不进 `Settings`：旧版本读不了多一个字段的 `settings.json`（ADR-0059），而它本来就只管这个窗口的样子。
- **不闪**（`lib/lamps.ts` 的 `litNow`）：一轮结束后灯再留 15 秒，从最后一次看到它在做算起，这时悬停写“刚停下”。下一轮接上了，就像没有停过。等你决定和额度用完不留，用户答完马上就没有。
- **不重画**：每 5 秒读一次，页面看不见时不读。灯放在 React 之外的 `LampStore` 里，没变的保持同一个对象，每盏灯只订阅自己的项目；一个智能体走一步，两百个项目里只重画那一盏。悬停的那句话里有分钟数，指上去时才算；“已经 8 分钟没有动静”这样本身带时间的，后面不再加一个时间。
- **读不到**：30 秒没有回答就全部熄灭，因为没有人知道现在是谁在做。一直不回答的请求也算：每个请求最多等 30 秒，所以最晚 35 秒左右熄灭。
- **读屏软件**：灯的名称只说项目和状态，不随每一步变。开始、每次等你决定、结束时各念一次（`aria-live`）；同一句话第二次出现时换一个新的元素，否则读屏软件不会再念。中间的步骤、多一个对话、答完接着做都不念。刚打开页面，或者窗口藏了很久再回来，只显示现状，不念。
- **键盘**：焦点在一盏灯上、灯灭了，焦点移到同一行的项目按钮，不会掉回页面开头。
- **点灯去工位**（`logic/openDesks.ts`）：打开那个项目的看板，直接到“工位”，只这一次，不改看板记住的那一页。还没打开就去了别的项目，这次点击就作废。玻璃界面窄于 1024px 时，“问 AI”会盖住看板，点灯时把它收起；经典界面的看板总有一部分露在旁边，不收。打开着它的工作目录时留在工作目录里。早就有的冲突和上次打开的文件不抢在前面，之后新出现的冲突照样跳出来。

### 5.118 在别处进行的对话（FR-164）

取舍见 ADR-0065。“用量”上方的来源多一组“外面的对话”，和“本程序”“派出的任务”并列。至少允许读取一个智能体的对话（5.27）才有这一组；都没有允许时，“派出的任务”那一组写明去哪里打开。三个名字说的都是**在哪里用掉的**（所有者 2026-12-27 提出）：以前叫 API、智能体、外面的对话，API 一组里也有订阅和本机模型，外面的对话也是智能体。

**怎样算一条回答**

- Claude Code 按 `message.id`：一条回答分几行写，每行都有同样的编号和用量。没有编号时用这一行的 `uuid`。报错和 `<synthetic>` 不是回答。
- 一个 token 都没有的不是回答：Codex 也会单独报告对话有多满，那时只有总数。
- Codex 的输入包含从缓存读的和写进缓存的，拆开算，因为价格不同。
- Codex 的记录没有回答的编号，用对话的编号加上累计的三个数字（`total_token_usage`）：额度变化时同一条会重复写，抄过来的开头也一样。抄来的部分按原来的对话编号，抄完以后的按新对话的，否则两个对话分开以后恰好走到同样的三个数，会少算一条。从哪里分开看 `thread_settings_applied`：Codex 抄完就写一行，带着新对话的编号；抄来的这种行仍带原来的编号，所以抄了几层也分得清（2026-12-27 对照 0.150 和 0.169 的源码）。更早的记录没有这一行，三个数都一样时仍算一条。
- 编号只留 64 位的摘要。同一个编号只算一次：token 取大的，时间取早的，归给开始得最早的那个对话。先读哪一份，结果都一样。
- 日期按用户的时区分，和账本相同：服务只存时间，查看时再分天。**每一天用它当天的时差**（FR-177，ADR-0075）：页面传时区名和现在的时差，`engine/zone.rs` 查出这个时区什么时候改过时钟，`domain/zone.rs` 决定一个时刻是哪一天、一天从哪一刻开始。认不出名字时，全年用现在的时差。夏令时开始和结束的那两天是 23 和 25 小时；有的地方在午夜改时钟，那天从 1 点开始。

**怎样和任务分开**

- 一个对话的编号在任何一个任务的文件里（`tasks/`，包括已经移除的项目），就是从这里派出的。智能体一报出编号就记下，不等任务存盘；编号另外记在 `talk-usage/tasks.json`，任务删掉后仍然认得。这份清单读不出来时不改写它，新的编号先留在内存里，下次再读；这期间删掉的任务可能算重，所以两个智能体都写“数字可能不对”。
- 每次读记录之前先查任务，所以任务的回答不会先当成外面的显示出来。
- 派出的帮手跟着它的对话：Claude Code 的在 `<对话>/subagents/` 里，Codex 的沿着上级的编号往上找，最多 8 层。
- 一条回答所在的对话里只要有一个是任务，就不算。例如用户在终端里把任务的对话分出去接着说：前面抄来的不算，后面新说的算。
- 用户没有分出去、直接在终端里接着任务的对话说（ADR-0076）：
  - Claude Code：新说的算在这里。任务的每一轮只算自己的（5.42），所以不会重复。按每一行的 `entrypoint` 分：`sdk-cli` 和没有写的算任务，其他的算外面。用户自己写脚本（`claude -p`）接着说的分不出来，两边都没有。
  - Codex：不算。任务的下一轮报的是整个对话的累计数，会把它带进账本；任务不再运行就两边都没有。

**程序和项目**

- 程序看 `entrypoint`（Codex 看 `source` 和 `originator`）：终端、桌面版、编辑器、脚本。不认识的写“记录里没写”，不去猜。
- 项目按对话开始时的文件夹，worktree 算它所属的项目。读的时候就记下项目，worktree 删掉以后仍然认得。不在列表里的文件夹合成一行“其他文件夹”；接口和界面都不写出路径。

**金额**

- 只写“走 API 约多少”，查看时按公布的价格折算。加速或打折的档位不在价格表里，写“未知”。Codex 只在用户改设置、或者从别的对话抄出一个新对话时写下档位，没写就可能是设置文件或模型自己的默认，所以只有明写 `default` 的才有金额，多数是“未知”；合计里缺了几次就写“至少”，并在下面说明有几次。
- 日历默认按 token，可以换成“API 价格”，不叫“费用”。额度、提醒和另外两组的合计不读这些数字。

**读得快不快**

- 只在有人看这一组时读，没有定时任务。一秒内的几个请求只读一次；窗口开着时每分钟看一次，还在读时每 2 秒，窗口看不见时不问（`useResource`）。
- 读在后台进行，一次一份，最近的先读。300 毫秒内读完就直接给出结果，否则先给已有的数字，`reading` 写明读了几份、一共几份。
- 每份记录记住大小、修改时间和读到的位置。没变的只看一眼；变长的从上次的位置接着读，前面那段的校验对不上或文件变短了，就从头读。最后一行没写完时留到下次。
- 大多数行是工具的输出，先找几个字，没有就不解析。
- 估算（没有实测）：2000 份、5 GB 第一次要读十几到几十秒，之后每次看 2000 个文件的大小，约 10 到 20 毫秒。5 万条回答约占 3 MB 内存和硬盘。
- 每读 64 MB 和退出时存一次位置。先存数字，等它真的写到硬盘上（`Journal::sync`），再存位置，所以中途断电只会多读一次，不会少算；同一条回答存了两次也只算一次。
- 文件夹属于哪个项目要看硬盘，每个文件夹只查一次，查的时候不占着锁。

**读不出来的时候**

- 有一样写不进去或打不开（硬盘满了、文件坏了）：放弃内存里那个智能体的数字，下次从硬盘重新打开，再接着读。否则内存里已经“数过”的，就再也不会写下去。另一个智能体照常。
- 接口的 `failed` 写明是谁，界面写“数字可能不对”。这时不说“没有外面的对话”。
- 一份记录读不出来，不影响别的，`unread` 写明有几份；每次查看都会再试。刚被删掉的不算。
- 被停下来的读取不算读完：接口仍然写着在读，下一次查看重新开始。
- 日历只有 400 天，更早的数字留着，给项目的总数用（5.127）。

**许可**

- 设置里停读前先说明会清除所有项目中该智能体的外部对话用量，恢复后只能从仍在的对话记录补算。
- 每个智能体分开。明确不允许时，马上停止读取，并删掉它的整个文件夹；检查和写入在同一把锁里，正在读的那份不会再写回来。还没有数字可删的时候说了不，读取在打开之前会再问一次许可。
- 没有回答（新设置，或设置文件坏了）只是不读、不显示，不删。
- 接口的 `agents` 写明数了谁的。只允许一个时，界面写明另一个没有算。

**测试**：记录都是编的，文字里放一句话，查它没有出现在数据文件夹里，存下位置以后再查一次。`tests/talk_usage.rs` 查抄来的回答、任务和它的副本、没写完的一行、变短的文件、中途停止、许可、午夜前后的两个时区、账本不变；`tests/talk_usage_trouble.rs` 查读到一半时撤回又允许、一个智能体失败、写不进去、读不出来的记录、坏了的任务清单，并用命名管道停住读取，查“还在读”和许可；`talk-usage.spec` 在两套界面里查同样的事。

### 5.119 MCP 单独一页（FR-166）

- “设置 → MCP”是“问 AI”使用**别人的**工具；反过来，让 Claude Code 和 Codex 使用本程序，仍在“AI 服务”里。两页各有一行指向对方，不放在一起，因为方向相反，容易看错。
- “AI 服务”里只留个数（`features/mcp/ServersLine.tsx`），清单只有一处。
- 数据没有搬：仍是 `mcp.json` 和密钥环里的 `mcp:<编号>`。
- 上面分“已添加”和“市场”。这个版本没有市场时（5.120）只有前一半，不显示切换。
- 手动添加或编辑时，`mcp_bad_address` 在出错的输入框旁只说明当时选的命令或网址。
- **修改只传改了的部分**（`ServerChange`，每一项都可以没有）。窗口里的内容可能是旧的，整条写回会把旧命令和刚收回的许可又写回来。许可只能在这里收回（`forbid`），放行只发生在询问的地方。
- 命令、来历和密钥存在三处，合起来才有意义。读或写都拿着同一把锁（`Servers::whole`），一处没存成就三处都退回。
- 移除时先停下它、再删密钥、最后改清单：后面出了错，密钥也不会留在密钥环里没人能删。
- 密钥环没回答时（5.36），清单里写“暂时读不到密钥”（`secret_unread`），服务器不启动，也不会不带密钥就去连。添加时先存密钥，再放进清单。

### 5.120 MCP 市场（FR-167）

取舍见 [ADR-0066](adr/0066-find-mcp-servers-in-githubs-directory.md)，当时的调查见[方案](plans/2026-12-26-mcp-market.md)。

```
 市场页 ─► workspace/servers/market.rs ─► engine/mcp/market.rs ─► GitHub 的 MCP 目录
                     │                          │ entry.rs：JSON ─► Entry，不认识的当作没有
                     ▼                          ▼
             mcp.json、密钥环、          domain/mcp_market：发布者、命令、要填什么、
             mcp.more.json               或者不给添加的原因
```

**什么时候联网**：

- 同意之前一个请求都不发，由服务拦住（`mcp_market_off`），不只是页面不问。同意记在 `mcp.more.json`，市场页最下面能收回。
- 搜索停下来 0.6 秒或按回车才发，至少 3 个字符。中文和德文的常用词按随程序带的小词表换成英文（`domain/mcp_market/english.rs`），页面写明实际搜的词。
- 打开添加的窗口、点“检查新版本”，发送的是服务器在目录里的名称。不定时检查。
- 只问同意过的那一个地址：不跟着跳转，20 秒为限，回答最多 5 MB。结果在内存里放 5 分钟。

**目录的内容不可信**：

- 命令由本程序拼：`npx -y 包@版本`、`uvx 包@版本`、`docker run -i --rm 镜像`。不经过命令行解释；拼好的一行拆开后必须和原来一样，否则不给添加。
- 不给添加的写明原因（`Refusal`），留着源代码的链接：没有固定版本、不从公开的仓库来、参数会扩大权限、密钥要写在命令或地址里、名称不合规矩、地址不是 https 或指到本机和局域网、SSE、别的安装方式、被目录撤回。
- 文字只当普通文字显示，去掉看不见的字符，超过 300 个字符截断。不加载图片。
- 每段文字最多读 10 000 个字符；规则只接受 2 000 字节以内的，更长的不给添加，不截断，因为截断后就是另一个意思了。
- 版本按 npm（semver，每段不超过 2^53−1）和 PyPI（PEP 440）的语法严格核对。差一点的（`1.0.0-a..b`）npm 会当成标签，发布者随时能换掉它指向的内容。
- `localhost/…` 的镜像来自本机的仓库，不给添加。

**看到的就是会保存的**：

- 页面不自己拼命令。每改一个字，就问服务会保存什么（`/mcp-market/shown`、`/mcp-servers/{server}/update/shown`）。`Way::shown` 和 `Way::fill` 用同一个函数，所以两者不会不同。默认值、目录写死的变量和请求头也都列出来。
- 人填的内容盖成 `•••`，不管目录有没有说它是密钥；目录自己写的值照原样显示。
- 没有回答的用默认值，清空的表示不要。可以不填又没有默认值的参数不写进命令。
- 同意时带回两个编号：`hash` 对应目录里的内容，`seen` 对应显示过的命令和变量。有一个对不上就不保存（`mcp_market_changed`），请用户重新看。

**添加和运行**：

- 添加只保存，关着。第一次由“运行一次”启动，成功了才打开；没运行过的打不开（`mcp_never_ran`）。第一次要下载，等 10 分钟，以后 1 分钟；更新以后又要下载，所以也等 10 分钟（来历里的 `fetched`）。
- 正在启动的随时能停：窗口里和清单上都有“停止”，移除、关掉和更新也会停下它（`servers/starting.rs`）。刚连上时再核对一次清单，已经移除或换了命令的不留。
- 它在自己的进程组里运行，结束时连同它启动的一起结束（`tree::Ending`）：真正的服务器是 `npx` 的子进程。Windows 上由 `taskkill /T` 从 `npx.cmd` 往下找，所以要在它退出之前。
- Windows 上的 `npx` 是批处理文件，`cmd.exe` 会把参数再读一遍。空格、引号、`%` 和 `&` 由 Rust 的标准库转义，转义不了的（换行）启动失败。`mcp/batch_tests.rs` 用一份真的批处理文件核对，只在 Windows 上运行。
- 只给它 `PATH`、个人文件夹、语言、代理这几类环境变量（`mcp/process.rs` 的 `is_needed`）和用户填的。手动添加的照旧拿到全部。**这不是隔离。**
- 回 401 而目录没有写要什么密钥时，说明它要在网页里登录，这里还不支持（`mcp_sign_in`）。
- 只允许本地模型的项目默认不用来自市场的程序，在它的设置里逐个项目放行；手动添加的不变。目录看不出一个程序会不会把内容发到网上。
- 命令不能改，接口也拒绝（`mcp_from_market`）：改了就没有来历，会像手动添加的一样拿到全部环境变量。变量和请求头一项一项换。只有 `mcp.json` 被别的程序（例如 1.0.0）改过、和来历里记的不一样时，来历才作废。

**新版本**：

- 显示前后的命令和变量、多要了什么、哪天发布。更新后开关不变、也不启动，但“以后都允许”的工具重新问，因为同一个名字可能换了做法。更新没存成就退回原来的。
- 地址换了服务器（主机名或端口）时，旧的密钥不带过去，窗口里写明新的服务器，请用户重新填。
- 目录里撤回了或没有了的，在清单上写明，不替用户移除。目录里最新的比装着的还旧，也是撤回了。
- 一个没查成（读不懂、太忙）就标明“没能检查”，接着查别的：后面的可能正是因为有害才被撤回的。以前查到的提醒留着。连不上时不再一个个等。

**来历**在 `mcp.more.json`，不写进 `mcp.json`，否则退回 1.0.0 时整个文件打不开。同意也写在这里，因为 1.0.0 同样会拒绝多了字段的 `settings.more.json`。一个 `Bearer` 令牌照 1.0.0 的样子存，别的请求头连名称一起存进密钥环。`tests/mcp_files.rs` 抄了一份 1.0.0 的类型，两个方向都试。

**测试**不问真的目录：引擎用 `with_mcp_market` 和 `with_runners`，浏览器测试用 `e2e/directory.ts`。`OWO_GIT_AGENT_MCP_MARKET` 换掉地址，只在数据文件夹是另外指定的时候有效。

### 5.121 自动播放的引导（FR-168）

第一次打开时先放一段会动的短片，再添加项目。选它而不是录像的理由见 [ADR-0067](adr/0067-guide-from-real-parts.md)。

**先后**（`logic/guide.ts` 的 `GuidePage`）：

| 页面 | 是什么 | 之后 |
| --- | --- | --- |
| `welcome` | 语言、外观、界面，和“看一遍”“自己一步步看”“跳过引导” | `film`；跳过时，没有项目的去 `projects`，有的直接关掉 |
| `film` | 短片，占满标题栏以下的整个窗口 | `more`；中途离开和跳过一样 |
| `more` | 挑进阶的几章看，或者直接开始 | `film` 或 `projects` |
| `projects` | 填好文件夹就能查找项目，找到后按所选数量添加，也可暂不添加。相同目录只列一次，显示已选数和可添加数，可全选或清空 | `ready` |
| `ready` | 还有什么没设置，有项目时有“带我认位置” | 关掉、去 `tour` 或返回 `projects`，保留文件夹和选择 |
| `tour` | 在真实的窗口里依次点亮各个位置（`Tour.tsx`） | `ready`，并回到开始前打开的那个视图，手机上收在“更多”里的也一样 |

从设置里打开时（`way` 是 `settings`），看完或关掉都回到设置。从提示里打开时（`page`）只是关掉。

**时钟**（`logic/film.ts` 的 `useFilm`，计算在 `lib/film.ts`）：

- 一章（`Chapter`）有一到两步，一步配一句话，分成几拍（`Beat`）。画面只取决于步和拍。一步的长度取两者中长的：动作的时间，或读完这句话的时间（中文每秒 5.5 个字，英文和德文每秒 15 个字母）。
- 自动播放时一步接一步。按了“上一步”“下一步”就改成手动，停在每一步的最后，直到再按“播放”。
- 窗口失去焦点、被切到后台，或上面盖了别的弹窗，就停下；回来时从这一句重新开始。自己按了暂停的，回来还是暂停。把窗口点回来的那一下不算点画面，否则刚接着放又停了。
- 动效关掉时没有时钟，每一步直接显示做完的样子。一直转的标志（“正在做”）这时停住，手动停在一步的最后时也一样。
- 按键：空格是暂停和播放，左右键是上一步和下一步，Esc 离开。焦点在按钮上时，空格按的是那个按钮。
- 进度条和剩余时间每秒更新 60 次，直接写进元素，不经过 React。

**章节**（`logic/chapters.ts`）：基础 7 章 `BASIC`，进阶目前 4 章 `EXTRA`（看板、工位、AI 帮手、交给智能体）。只列做好了的。每个视图由哪一章介绍写在 `EXPLAINED`，新视图不写就过不了类型检查。更新的一步可指定新的字幕键，画面与时钟用同一句。基础部分三种语言都不超过 90 秒，由 `film.test` 检查。

**场景**（`features/guide/film/scenes`）：

- 用真实的控件搭，数据在 `sample.ts`，按 `api/types` 写。不发请求，不读项目。
- **按真实的流程演**：按钮和询问用程序自己的文案键，程序会先问的地方，场景里也问（`parts.tsx` 的 `Asked`）。读对话要先得到允许，话里要写明。
- 项目一章演示先查找再添加，冲突分两步演示选择结果和确认保存，再指向“完成合并”。工位字幕说明保留额度和桌面托盘入口；引导在看板上点亮“任务”，说明任务和读代码许可，互看对话的范围和许可在看板“用法”中说明。
- 整个画面是 `inert`，对读屏软件隐藏：里面的按钮按不了，要说的都在上面那句话里（`aria-live`）。这一处先空着出现，过一会儿才写字，否则第一句读不出来。
- axe 不看 `inert` 的内容，所以 `film.spec` 先把它去掉，再单独查文字够不够清楚，浅色和深色各一遍。不要用变淡来表示“没选上”。
- 指针去的位置用 `data-at` 标出，也可以是一行的 `data-key`。窄窗口里没有显示的位置就不指。
- 位置的变化用 `lib/flip.ts`，和预演的动画相同。为此两套界面 `Files` 的每一行都有 `data-key`。
- 窄窗口用容器查询决定省掉什么，因为场景只占窗口的一部分。宽度和最低的高度用 `rem`，内容多了会长高：放大字号时换成窄的排法，不会切掉。
- 场景和播放器打开时才加载（`parts/part.tsx`）；弹窗本身一直在，没加载成时能重试。

**记住什么**（`lib/watched.ts`，`localStorage` 的 `owo-guide`）：基础部分停在哪一章（记名称，以后在前面加了章节也不会错）、看过哪些章、有没有听说过新的引导。第一章里停下的不算。只有看到最后一步结束、或用“下一步”走完的才算看过，跳过的不算。

**已经在用的人**：只告诉一次。更新后第一次打开的窗口“更新成功！”里多一个“看新的引导”；没有出现那个窗口的，在角落里提示一次。两者只出现一个。这个窗口从没打开过程序的（没有 `owo-last-version`）不提示：可能是新用户换了浏览器。

**设置**：“设置 → 通用”的“使用引导”（`GuideSettings.tsx`，两套界面共用）有“接着看”“从头看”“带我认位置”和每一章一个按钮，看过的打勾。
从设置开始认位置时，等设置关掉、底栏恢复后再挑导览位置，然后显示导览卡片。

### 5.122 一个对话的几个文件（FR-169）

取舍见 [ADR-0068](adr/0068-one-conversation-in-several-files.md)。

对话很长时，Claude Code 有时另开一个文件接着写，开头是摘要和抄来的最后几条。用户眼里还是同一个对话，所以处处都算一个。

**只有一处判断**：`domain/work/goes_on.rs` 的 `Family`，条件见 5.93（有编号相同的回答，而且只有一份接着往下说），由 `board/kin.rs` 去问。看板、垃圾桶、阅读和查找直接用它的结果；工位、对话列表和关系图也用同一个结果（`whole.rs` 的 `Files`），不再按记录另算一次，所以两边总是一样。Codex 接着写同一个文件，从不合并。

**按整个对话算时间**（`workspace/at_work.rs` 的 `keep_since`）：最近 7 天有没有动静，看整个对话最后的时间，要么带上全部文件，要么都不带。否则 10 天前的开头会不见。详情页也一样；点开的那个不管多旧都读，归档的也是。

```
每个文件一个 Talk ─▶ 新的一份里都有的拿掉 ─▶ kin::whole ─▶ 没有意义的拿掉 ─▶ 找卡片
                     （replaced.rs）         文件合成对话      （trash.rs）
                                             分叉的互相记下
```

- **编号**：对话的编号是最新文件的，标题也是；`Kin.before` 列着旧文件的。任何一个编号都找得到整个对话（`Talk::is`、`all_of`）。在终端或桌面版里接着说，用最新的编号。
- **卡片的编号**由对话的第一句算出，所以接着说多少次都不变。分出去的那个用自己的第一句和分开的时间算，原来的那个保留原来的编号。
- **旧看板的几张卡片合成一张**（`Board::join_talks`，在 `throw_away` 之后、`merge` 之前）：最新文件的那张说了算，它没说的由旧的补上，包括标题、说明、栏目、归档、标签、重要程度和指定的对话。手动排的顺序取同一栏里最靠前的位置。去掉的编号记进 `Numbering.moved`，开着的窗口照样能保存。
- **分叉**（`Kin.fork`、`forked_at`）：两份后来都有新的回答，是两个对话，同名也各有一张卡片。旧的那份只有全部满足下面几条才算“改写后重发了”，别的都留在看板：
  1. 它的每一条回答在新的那份里都读得到（`has_all`，见 5.56），缺的只是最后没有得到回答的那一句；
  2. 它最后的动静早于新的那份第一句自己的话，时间也不缺；
  3. 新的那份得到了自己的回答，不是只有一条报错；
  4. 它没有做过新的那份里看不到的改动（`Mark.changes`）。用过不认识的工具或命令，就当作改过（`work/changes.rs`）。有第 1 条在，这一条很少单独起作用。
- **工作的统计**：收进垃圾桶的那份没有自己做过的事，所以不在对话列表和工位里；它的编号仍然领到新的那份。留在看板的分叉各算各的，抄来的部分只算在原来那份里。
- **阅读**（`transcript::whole`、`talks/said.rs`）：从最早的文件读起，抄来的消息按编号、时间和内容认出，只出现一次。新文件里第一条自己的消息带 `new_file`，界面在它上面写一行小字“在这里换了文件接着说”。中间的摘要不显示，因为它说的内容前面都有。查找也这样读，所以几个词分散在不同文件里也找得到。
- **第三个文件** `<项目>.beyond.json`：1.0.0 遇到 `more.json` 里不认识的字段或取值就打不开看板，所以新内容写在这里：每个对话的旧文件、分叉、说过的垃圾桶，以及垃圾桶里每个对话的文件和“改写后重发了”。`more.json` 里把这个原因写成 `copy`。它不拒绝不认识的内容，以后加东西不用再开第四个：里面的条目用自己的类型（`Link`），不用会拒绝的 `Source`；读不懂的一条（例如别的智能体）单独略过，别的照样读。
- **不多读一遍**：每个文件仍只在变化后读一次，读的时候顺便记下每条消息的编号和时间（`Course.trail`），合并在内存里做。

### 5.123 归档的对话和用户自己的垃圾桶（FR-170）

取舍见 [ADR-0069](adr/0069-archive-apart-from-trash.md)。

| | 归档的对话 | 垃圾桶“你删掉的” | 垃圾桶“程序收走的” |
| --- | --- | --- | --- |
| 怎么进去 | 桌面版归档的，或在这里归档 | 对话或卡片菜单里的“移到垃圾桶” | 规则分拣（5.56） |
| 在哪里看 | “对话”最下面，平时收起，写着个数 | 垃圾桶 | 垃圾桶 |
| 卡片 | 留在原处 | 不显示，东西都在 | 没有 |
| 能不能删 | 不能，先取消归档 | 看过清单、确认后 | 同左 |
| 记在哪里 | `Beyond.archive`，只记和桌面版不同的 | `Beyond.binned` | `more.json` 的 `trash` |

**移到垃圾桶**（`Board::bin`、`Workspace::bin_talks`）只记下对话的编号、标题、最后的时间和有哪些文件，不碰文件，也不碰卡片：

- 来源全在这一组里、或者已经从这里永久删除的卡片算作“盖住了”（`is_binned`，由 `is_covered` 查；AI 归纳的卡片也算，它盖住的别的卡片这时重新出现），看板、查找、归纳和指定对话都看不到它。卡片仍留在 `cards` 里，所以放回来时标签、位置和内容不用恢复。别人这时重新排了顺序，盖住的卡片跟着它前面那张走（`with_binned`）。
- 移入前用 `trash/preview` 区分原对话仍打开、文件一小时内改过、状态未确认、已归档和属于任务，移入时再核对。不能移的（几个里有一个不行就都不移）：开着或一小时内有动静（`talk_running`，和删除前用同一个检查）、归档了（`talk_archived`）、属于一个任务（`talk_of_task`）。
- 之后又有了新消息，或者有人从它的完整副本接着说（分开的时间晚于移过来的时间），就回到看板，记进 `returned`，看板上面有一行字，点“知道了”后不再提。扫描开始得比移动早时不算。
- 永久删除后，记录和盖住的卡片一起去掉（`forget_binned`）。文件只是找不到了，就不列出来，也不当作删了。
- 放回以后和没有移过一样，什么都不记。撤销放回时，各回各的组。
- 程序收走的已经在垃圾桶里，再移一次不算错；要归档就得先放回（`talk_in_trash`）。窗口慢了一步时才会遇到。

**归档**（`domain/board/archived.rs`）：先看用户在这里说过什么，没有说过才看桌面版。桌面版的一条记录里有现在的文件和以前的文件，先用现在的编号找，再用以前的；同一个编号有两条记录时，有一条没归档就算没归档。

- 归档的不出现在对话的列表、方块、关系图和时间里，它的子代理也不出现；“还有几个更早的”不数它们。最近 7 天的后台命令照样算上，因为是真的跑过。工位、灯和用量不变。
- 归档的列表打开时才读，多于 6 个时能按标题和第一句话查找。没有勾选框，也没有删除。

**读取桌面版**（`talks/app.rs`）：文件夹是系统的配置目录下的 `Claude/claude-code-sessions`（Linux `~/.config`，macOS `~/Library/Application Support`，Windows `%APPDATA%`）。环境变量 `OWO_GIT_AGENT_CLAUDE_APP_DATA` 可以换成别处；测试的数据文件夹里固定用 `agents/claude-app`，不会读到真实的。

- 只有允许读取 Claude 的对话时才读；询问和设置里写明这个文件夹。
- 只取三个字段，别的一个字都不留，不进日志、错误和接口。单个文件最多 4 MB，最多 5000 个、5 层，不跟随链接；读不懂就跳过。文件没有变化时不重读。
- 工位、灯和对话列表每隔几秒就问一次，15 秒以内用上次的答案，不再走一遍文件夹；用户自己点的（读取看板、打开归档、移动、删除）总是重新看。
- 从不写进去。

### 5.124 服务占多少内存（FR-171）

取舍和量过的数字见 [ADR-0070](adr/0070-one-thread-and-shared-acts.md)。一个大项目一周有十几万条动作，工位每 5 秒要用全部。所以有三条规则：

**动作大家共用一份**（`Arc<Act>`）。读文件的、整理好的记录（`Log`）、合成一个的对话（`whole.rs`）和每次回答（`Played`、`WorkPage`）拿的是同一条。

- 只有要说得不一样的那一条才复制：改到了哪个工作目录、被停下或过了时限、换成对话的编号、提交的完整编号。先看要不要改，再调用 `Arc::make_mut`；它在没有变化时也会复制，所以不要对每一条都调用。
- 记录里的动作一读出来就写上是谁做的（`Acts::of_actor`），否则每条都要为了名字复制一次。
- 说过的话（`Words`）也一样，读文件的和整理好的记录共用。
- 接口里的样子不变，`shared_records.rs` 比对了原文。

**固定的一个线程**（`engine/one_thread.rs` 的 `OneThread`）。工位、小卡片、对话列表、时间线、单个对话和灯的入口都在 `workspace/from_records.rs`，每个只做一件事：把工作交给这个线程。真正的内容在各自文件的 `read_…` 里。

| 遇到什么 | 怎么办 |
| --- | --- |
| 几个请求同时来 | 轮流。等 Git、等文件时别的接着算；`scene` 是最长的一步，算完主动让一次 |
| 窗口关掉、换了页面 | 请求没人等，工作在下一次等待时停下 |
| 一项工作崩溃 | 只丢这一项，下一项照常算。回答 `00001_unexpected`，不带崩溃时的话，里面可能有对话的内容 |
| 线程 10 秒没有反应 | 换一个新线程，后来的请求用新的。卡住的那个回来以后做完手里的，再自己结束 |
| 程序退出 | 不等它；它只读，没有东西要保存 |

读文件和 Git 的输出不在这个线程上，它们在这个运行时自己的后台线程里。新加的、每隔几秒就要从记录算一遍的内容，也从 `from_records.rs` 进去。

**留着的会过期**（`workspace/forgetting.rs`，每分钟看一次）：

- 工位的最后一份 8 秒后就没有用了，没人看时最多约一分钟后丢掉。
- 一份记录三天没人要，就丢掉读懂的内容和读到哪里（`talks/unused.rs`、`follow.rs`），下次从头读。按“上次有人要是什么时候”算，不按文件的时间；Codex 把所有项目的对话放在一起，所以只有属于正在看的项目时才算“有人要”。
- 开着的项目里很久没有新内容的对话，只丢“读到哪里”，看板上的内容还在；它又有新内容时从头读一次。
- 只丢能从文件重读的。钩子说的步骤、给“撤销”留的卡片、还没存盘的用量各有自己的规则，不在这里。

**怎么量**：`python3 scripts/measure_memory.py` 编一个同样大小的项目，另开一份服务，按页面的节奏、三倍速度问 7 分钟，超过 400 MB 就以 1 结束。`--compare <旧的程序>` 比较两个版本的回答是不是逐字节相同。它不碰正在用的服务、设置和对话，三个系统都能跑。

### 5.125 点了以后平滑地变（FR-172）

每一处原来怎样、现在怎样，列在[清单](plans/2026-12-26-smooth.md)里。这里写规则。

**什么时候动**（`lib/byHand.ts`）：最后做的一件事是点击（鼠标、手指、Enter、空格，或者用鼠标选了一项），并且过去不到 2 秒。只有这一处判断，部件都来问它（`mayGlide`），所以打字、方向键、快捷键、拖动和定时刷新不用各处排除。按下鼠标或别的键，上一次点击就作废。动效关着时一律不动。

| 变化 | 部件 | 怎样 |
| --- | --- | --- |
| 展开、收起 | `parts/Unfold.tsx` 的 `Unfold` | 高度从 0 到全高，同时淡入 |
| `<details>` | 同一个文件的 `Details` | 一样；按键、读屏和页内查找仍由浏览器管 |
| 清单的行 | `parts/Gliding.tsx` | 滑到新位置，新的淡入，去掉的在原处淡出 |
| 切换和筛选 | `parts/useBrings.ts` 的 `useBrings` | 新的淡入，旧的马上没有 |
| 加载完成 | 同一个文件的 `useReplaced` | 内容淡入 |
| 菜单、消息 | `parts/moves.css` | 菜单从按钮那边出来；消息原处淡出 |

- **时长各用自己的**：`--p-unfold`、`--p-glide`、`--p-ease` 在两套界面的 `tokens.css` 里分别指向自己的变量。
- **收起后不在页面里**，所以键盘走不进去，读屏软件不念。正在收起的部分马上是 `inert`；焦点在里面时先还给打开它的按钮（`buttonOf`：上面最近的、带 `aria-expanded` 的，没有就取最近的控件）。
- **中途再点一次**，从现在的高度往回走，路短用的时间也短。动画放着的时候照样能点，因为页面一开始就是最后的状态。
- **太长的只淡入**：超过窗口的高度，或里面多于 1200 个元素（`isTooLong`）。高度一次到位，所以每一帧都不用重新排版。多于 400 行的清单直接换。
- **行与行之间有空隙的地方**，多一个空盒子就多一份空隙。上面那一行先用负的外边距抵掉，随高度一起放开（`spaceAbove`），所以开头和结尾都不跳。
- **打开以后才取的内容**：盒子跟着内容长高（`follow`），同样只在刚点过时。
- **一行换到另一个清单**（暂存、置顶、看板换栏）：两边的 `Gliding` 用同一个 `flock`，行有相同的 `data-key`，就从旧位置滑过来。
- **淡出的行只是一张照片**（`.gone-row`）：不能点、不能选中，读屏软件不念，编号也去掉，不会被当成真的那一行。
- **有底色的面不淡**，只淡上面的内容，否则会透出后面的东西（`lib/arrive.ts`）。
- **关掉动效时，样式里的动画一帧都不画**：只把时长写成 0.01 毫秒，开头那一帧仍会画出来，整页、弹窗和菜单会空白一下。所以两套 `base.css` 再给它们负的延迟，一开始就已经放完。只用来等一会儿的延迟（`.tag-sum__wait`）自己写回来。
- **不能滑的地方**：对话的关系图，连线是按方块的位置量出来的，只淡入。引导的动画自己移动各行，里面的 `Gliding` 不动。
- **为什么不用 `::details-content` 和 `interpolate-size`**：只有新的 Chromium 支持，也不能在中途判断太长、抵掉空隙。浏览器的动画接口处处都有，`checks.ts` 的 `settled` 也认得，会等它们放完。

`smooth.spec` 用 `e2e/frames.ts` 逐帧记下位置：有动效时必须经过中间值，上下两部分之间始终没有缝；没有动效时一个中间值都不能有，整页也没有任何动画在放（`film` 的 `moving`）。打字时一个字母一个字母地看：每个字母都可能少掉几张卡片，其余的每次都直接跳到新位置。

### 5.126 拦住外部智能体的 Git 命令（FR-173）

同一条 `agent-hold` 在这里的 Git 判断之前还会检查订阅保留线（5.141）。两个用途各有开关，只有明确断开共用钩子才同时失去两种外部检查。下面是 Git 这一条路径。

取舍和核对过的事实见 [ADR-0072](adr/0072-hold-git-of-agents-outside.md)。

```
 智能体 ─每条终端命令─► owo-git-agent agent-hold
                         │ 任务里？没有项目要问？没有会改东西的 Git？ ─► 不出声，照常运行
                         ▼
                 GET /agents/holds ─► 证明是本程序？ 不是就当服务不在
                         ▼
                 POST /agents/holds ─► 是不是要问的项目 ─► 查密钥、预演、弹窗（5.77 的同一套）
                         │                                        │
 智能体自己运行 ◄── 同意 ┤◄── 留备份 ◄── 还是看过的那样？ ◄───────┘
 不运行，看到理由 ◄── 不同意、没人回答、备份没做成、正在关闭、证明以后断开
 照常运行，记一笔 ◄── 服务不在
```

- **读一行命令**（`domain/git_command/inline`）：像 shell 那样逐字读一遍，找出每个 Git 命令、它前面的 `cd`、它的输入，和它是不是**确定**：没有变量、通配符，也不在循环或 `||` 后面。`alone` 表示整行没有别的东西。它和 `shell.rs` 的 `only_git` 不同：那里读不准就整行不认，这里要尽量找出来。PowerShell 的规则不一样，找得到，但都算不确定。`tests/shell_words.rs` 拿它和真的 bash 对照。文件按层分：`quotes.rs` 读一个词，`reader.rs` 读一行，`runs.rs` 说每个命令做什么，`words.rs` 是各种程序的清单。
- **也看别的程序替它启动的**：`bash -c`、`bash <<EOF`、`find -exec`、`xargs`、`env -S`、`ssh-agent` 等。读不到结尾时，剩下的部分里有 `git` 就算一个没读懂的命令（`InLine::unread`），照样问。
- **在哪里运行**（`hold/spot.rs`）：跟着 `cd`、`pushd`、`popd`、`Set-Location` 走；`~`、`$HOME` 在这一行没改过它时换成真的文件夹。只有 shell 才知道的标成 `lost`。先问 Git（`Git::about`），它答不出来就看文件夹里的文件；还不知道的，按智能体站的地方算：那里要问就问，并写“位置不确定”；不要问就放行，由服务记一笔（`note_lost`）。
- **短名称**（`alias`）由钩子程序问 Git，一行里所有的加起来最多 3 秒，问不到的当作会改东西；以 `!` 开头的是另一行命令，算不确定。
- **钩子程序**（`engine/hold/program.rs`）：在 `main` 的最前面，不启动 tokio。先看消息里有没有 `git` 三个字母，再读命令，都不联系服务。只在三种时候打印：不同意、服务证明了自己却没有给出能用的回答、`go`（只对 Claude Code）。它自己崩溃时按“没读懂”来问。时限只有一个 `Clock`，从启动算起 640 秒；走动的钟和墙上的钟哪个先到算哪个，和 5.77 一样。
- **条目**（`follow/entry/hold.rs`）：`PreToolUse` 里单独一组，只管终端工具。外面那层 `sh` 总是以 0 结束：旧版本的程序不认识这个词，会以 2 结束，而 2 会拦下每一条命令。文字以后不能改，测试里钉住了。
- **门**（`engine/hold/gate.rs`）：`gate.json` 有端口和两把钥匙，只有服务开着、并且有项目要问时才在。钩子出示一把，服务带回另一把。先 `GET`，对了才在同一条连接上 `POST` 那一行（`hold/service.rs`），所以占用端口的别的程序读不到命令。
- **四种回答**（`Verdict`）：`go` 是整行都给用户看过，钩子才能替 Claude Code 说“允许”；`partly` 是同意了，但这一行还有看不到的部分，钩子不出声；`no` 带理由；`free` 是和要问的项目无关。
- **一行里有几个命令**：同一个文件夹里会改东西的收成一份 `Proposal`，在同一个副本里接着预演（`rehearse_row`）。停在第一个失败的、不确定的、要联系远程的、`clean` 或没法预演的，后面的列在“预演里没有”。标题用影响最大的那个（`weightiest`）。`git add` 后面的提交按全部改动查密钥。
- **一行里有几个项目或工作树**：每个文件夹一份 `Proposal`，放进同一个问题。`GitRequest` 本身是第一个，其余在 `also` 里，各有预演和密钥检查，警告合在一起；回答一次算全部，全部备份好才放行。备份之前任何一个变了，就整个重新问。
- **预演出错**（临时文件夹满了、Git 超时）：照样问，预演写“试着运行时出了错”，`trouble` 是遮住密码以后的原因。会丢掉没有备份的东西时仍然直接拒绝。
- **还是不是看过的那样**：只有一个命令时和 5.77 一样；几个命令时后面的依赖前面的结果，所以比较全部内容。
- **备份**：同意以后、放行之前。不确定的按“什么都可能丢”来备份。会丢掉没有备份的东西就拒绝，和申请时一样。备份做不成也拒绝，结局是 `unsaved`，原因写进清单和提示。
- **同意和运行之间**：本程序放行后马上松开锁，看不到智能体什么时候真的运行。界面 3 秒后重新读一次。
- **共用的一段**在 `workspace/requests/deciding.rs`：显示、等待、核对、再问、记结局。`Hand` 说明由谁运行。不受“暂停”影响，因为那是停用本程序的工具；不能“别再问”；同时最多 30 个，因为子代理会一起来。
- **在哪些项目**（`workspace/holding.rs`）：同意存在 `held.json`，和跟随的 `followed.json` 是同一种文件（`consents.rs`）。工作树算它的项目；项目里的另一个仓库、子模块要自己的开关。移除项目就收回。
- **漏看的**（`engine/hold/missed.rs`）：钩子程序往 `missed-commands.jsonl` 添一行：时间、哪个智能体、哪个项目、哪几种操作，没有命令；一行涉及几个项目就写几行，不知道在哪里的项目写空。`held.json` 或项目列表读不出来时宁可多记。最多 64 KB，满了再写一行“后面还有”（`full`）。打开时等别的窗口关掉再列出（`MissedOffer`），看过就删，期间新来的留着。
- **关闭**：退出之前，设置里的确认框说还有几条在等（`useHeldNow` 当场问一次）。关闭时每一条都得到“不同意”，理由写明可以再试一次。更新和安装在有命令等着时本来就不开始，算“还有 Git 没做完”。
- **退回没有 `agent-hold` 的早期构建**（Windows）：先在设置里断开。旧的 `owo-git-agent-start.exe` 不认识 `agent-hold`，会弹窗。

### 5.127 一个项目从头到尾用了多少 token（FR-174）

取舍见 [ADR-0073](adr/0073-add-up-what-a-project-has-used.md)。看板 → 对话的最上面有一张卡片（`features/Fact.tsx`）：名称“这个项目用了多少 token”，大字“至少 63.6 万”，小字写从哪天算起。平时只占这一张，因为来这一页是为了看下面的对话；旁边“最近 7 天的后台命令”是同一个部件，都收起时一样高。点开是一条分成四段的横条，每段的名称、数量和占比写在下面，总数不再写第二遍。

**加的是什么**

- 两边相加：`talk-usage/` 里属于这个项目的回答（5.118），和账本 `usage/` 里属于它的请求。从这里派出的任务只在账本里，所以没有一条算两次。
- 子代理跟着它的对话。worktree 算它所属的项目，删掉以后仍然认得；如果它自己也在项目列表里，就算它自己的。任务从列表里删掉以后，账本里的数字还在。
- 一次都没有读过就被删掉的 worktree 认不出是谁的，算在“其他文件夹”，不在这里。

**四种 token**：新读取、写入缓存、输出、从缓存重读，互不包含，相加等于总数。从缓存重读的放在最后，用灰色：它通常最长，单价最低。占一半以上时下面有一句话说明，免得只看总数以为很贵。

**展开以后**：按月、模型、智能体，和用得最多的十个对话。每行是名称、总数、同样的四色条（长度和最大的一行比）、四种各多少，和走 API 约多少。

- 对话按 token 排，不按金额：Codex 多半没有金额。一个对话的几个文件和子代理合成一行（5.122），点标题打开；在垃圾桶里的写明，不能打开；项目的对话里已经没有它的，写“对话列表里没有它”。
- 任务也在这十个里，标上“任务”。它的数字来自它自己的记录，只用来排这张表；总数用的是账本，不会重复。

**查不到的不写成 0**

- 总数永远写“至少”。一条都没有时写“还没有找到”；有请求但没说用了多少的，数字是“未知”，并写明有几次。
- 还在读、有智能体没能完整读取、有几份记录读不出来，都和“用量”里一样写明（5.118）。
- 没有许可的智能体写明名字，旁边的按钮打开“设置 → 看板”。
- **更早的部分**：第一份记录以前、用户自己有提交的天数（按 `user.email`，认得 `.mailmap`，所有分支），乘以之后每个有提交的日子平均用掉的，再减去账本里那段时间已经有的。今天还没过完，不参加比较；2025-02-24（Claude Code 第一次公开）以前的提交不算。能比的日子少于 5 天，或缺的天数超过它的 3 倍，就写“未知”。估算单独一行，写明怎样来的，不进任何一个合计；还在读或没有读全时不估。

**金额**：一行，“如果都走 API，约多少”，写明订阅不会这样收费。有几次查不到价格时写“至少”，全都查不到就写“未知”。

| 来自 | 怎样折算 |
| 外面的对话 | 和 5.118 一样 |
| Claude Code 的任务 | 用订阅的按公布的价格；账本里一轮只有一条，看不出每次请求多长，所以不算长文本加价 |
| 按密钥或点数收费的任务 | 记下的金额 |
| Codex 的任务 | 没有记下速度，未知 |
| 用 ChatGPT 登录的“问 AI” | OpenAI 公布的价格 |
| 本机的模型 | 0 |
| 其他服务商 | 记下的金额，或自己填的价格；都没有就是未知 |

**接口**：`GET /projects/{id}/tokens?offset&zone`，日期按用户的时区、用当天的时差分（5.118）。读记录的方法、频率和许可都和 5.118 相同，页面在还读着时每 2 秒问一次，平时每分钟一次。

**测试**：记录都是编的。`tests/project_tokens.rs` 查同一条回答在几份记录里、读两次、重新启动、任务和 worktree 删掉以后、记录删掉以后、900 天以前的、没有许可和收回许可、四种相加等于总数和每一张表、估算和“未知”、对话的名称。`project-tokens.spec` 在两套界面里查同样的事，还有三种语言和窄屏。

### 5.128 加星以后的道谢（FR-175）

```
 点“加星” ─► PUT /github/star ─► GitHub 确认 ─► { first, number }
 点“已经加过了” ─► POST /keepsake ───────────► { first, number: null }
                                                    │ first
                     features/thanks（画） ◄── lib/thanks.ts 的时间表（只有位置和时间）
```

- **什么时候放**：GitHub 确认以后才放，没加成功不放。只放第一次，取消再加时照旧只有一行提示。“第一次”由服务记住，所以浏览器和自己的窗口不会各放一遍。没登录的人在网页上加过，回来点“已经加过了”也放；这个按钮现在从“关于”页打开的窗口里也有。
- **第几颗**：加之前先问 GitHub 有多少颗，再加一。加完马上问，GitHub 可能还没算上。最多等 3 秒；查不到，或者这颗星早就在了，就不写数字，也不猜。
- **约两秒半的动作**：星星在按钮上蹲一下，跳起来，飞到窗口上方散成七颗小星；猫头鹰从下边探出头，看着它，张开翅膀跳起来接住，用脚站在窗口的下边上，被压得一沉，闭眼笑一下。整只猫头鹰和整颗星都看得见。话在这时出现，画面再停 2.7 秒让人读完，然后猫头鹰落回去。
- **时间表**（`scoreOf`）：每个部件一条，从 0 到 2500 毫秒，最后一格必须和不动时画的一样，由 `thanks.test` 检查。所以关掉动效的人直接看到最后一幅，内容相同；测试把时间停在任何一刻，截图都一样。改动作只改这张表，不要在样式里另写动画。
- **样子**：猫头鹰照着 `public/icon.svg` 的尺寸画，只有翅膀换成能抱东西的。颜色是 `--p-owl-*` 和 `--p-star*`，两套界面、深浅各一份，只用在画里，不表示状态。
- **不挡操作**：它在最上层，但接不到鼠标，也不拿焦点，不出声。Esc 只送走它，不关掉后面的窗口；正在打字或在终端里时，这个 Esc 照样给用户正在用的地方。
- **读屏软件**只听到一句（`lib/say.ts`）：“已加星，谢谢支持！你是第 128 颗星”。画面本身不念。窗口开着时，浏览器不念窗口外面的内容，所以这句话放进最上面的窗口；正在关掉的那个不算（`windowInPage`），否则句子会跟着它一起消失，什么也听不到。
- **留下来的**：立体办公室的门边墙上一颗星，门框上一只戴星星帽的猫头鹰。有星时窗户让开，镜头退一点，不让猫头鹰被切掉；没有星时办公室和以前一样。只多三种形状，也就是三次绘制（影子另算）。平面版里没有。取消加星就摘下来；登录后查到早就加过的，直接挂上，不补放动画。
- **收起来**：“设置 → 关于”，有星时才显示这个开关。
- 三件事（有没有星、谢过没有、收起来没有）存在 `star.json`，不进设置：已经发布的版本遇到不认识的设置会打不开（ADR-0059），而它们不会读这个文件。文件坏了只会少一次道谢，加星照样成功。

### 5.129 看得出一个对话做没做完（FR-176）

以前每个开着、没在工作的对话都写“开着，没在工作”，做完的和停在半路的看起来一样。

```
 记录 ─► spells（5.93 的规则）─► 工位的最后一段 ─┬─► 工位、灯、要你处理
          ▲ 标题的标记（mark.rs）                └─► outcome.rs ─► /work 的 outcome ─► 列表、平铺、关系图、详情
```

- **只有一条规则**：列表不自己判断，直接用工位的最后一段（`Seated::outcome`），所以两处不会说得不一样。不问模型，也不联网。`talk_outcome.rs` 和 `talk-outcome.spec` 对每个对话比较两处的答案。

  | 最后一段 | 列表写 | 颜色 |
  | --- | --- | --- |
  | 在做、在排队，或在等后台和它派出的 | 正在工作 | 蓝 |
  | 做完了 | 做完了 | 绿 |
  | 最后一行问了用户，或提问、计划还没回答 | 等你回答，写出问题 | 确认在等用橙，否则用灰 |
  | 清单没做完 | 停下了，还差 3 步 | 橙 |
  | 只有标题说还没完 | 停下了，等你接着说 | 橙 |
  | 等允许 | 等你允许 | 橙 |
  | 被停下 | 被停下了 | 灰 |
  | 出错 | 失败了，写出原因 | 红 |
  | 停在一步中间 | 看不出做没做完 | 灰 |

- **标题的标记只补充记录**（`Mark`）：没有标记也要对，因为多数人不写。最后一轮说完了话、没有问题、清单也没剩下时才看它：`[done]` 是做完了；进行中和计划那两栏的词（`[WIP]`、`[waiting]`、`[paused]`、`[TODO]` 等）是还没完；`[review]`、`[idea]`、`[backend]` 什么都不说明。`[done]` 也盖过问题和没做完的清单，但盖不过“被停下”和回答出错。只管现在，不改时间轴上以前的几段。子代理的标题是派给它的活，不看标记。
- **记录和钩子按毫秒比较**。记录里的新动作、用户回复和结束信号比钩子更新时，以记录为准。旧钩子不会把新一轮写成做完，也不会让已经停下的一轮继续亮灯。只有工具的开始和结束留 2 秒余量：几个工具同时跑时，一个刚好在另一个“等你允许”之后结束，不能把等待盖掉。钩子先报收尾时沿用记录里的清单。还差两步就写“停下了，还差 2 步”，只剩正在做的最后一步时才随回答完成。已经写出的结束原因和后台结果仍以记录为准。
- **两家都用派出关系识别子代理**。记录里的子代理上级（`parent.how = helper`）决定它归谁。另开的对话和副本各占一行；Claude Code 子代理编号里的冒号只用于找文件。子代理的提问和计划交给派出它的对话，工位和详情写“停下了”，提醒和项目灯不会因此要求用户回答。真正需要用户批准的操作仍显示等允许。
- **“做完了”说的是最后让它做的那件事**，不是整个对话。
- 工位和“要你处理”的当前问题也看 `Seated::outcome` 的 `waits`。未确认的问题在工位标灰，不列进提醒，原因写在工位的卡片里（“只是按最后一句话猜的”），对话清单里指到标签上才显示。点提醒切到所属队伍，打开工位后可以接着说。
- **橙色表示现在轮到用户**（`waits`）：对话关了，或超过一天没有动静，字和图标不变，颜色变灰，否则清单里全是以前的橙色。等允许的总是橙色。Codex 不写对话关没关，所以只看一天。子代理问的由派它的对话看，写“停下了”，不标橙。失败的红色一直在。
- **看不出来就不猜**：停在一步中间，之后没有动静，写“看不出做没做完”。
- **说明在哪看**：标签指上去，或用键盘走到这一行时，浮出一句话（`Tip.tsx`，位置和仓库卡片共用 `parts/useCard.ts`）；读屏软件随这一行的按钮念（`aria-describedby`）。问题和失败的原因有地方就直接写在下面，最多两行；详情里始终写全，触屏也看得到。看板的“用法”里有一条。
- **归档的对话不在列表里，但也要算**：带队的在等的那个可能归档了，它照样是“正在工作”。
- **不多读、不多记**：用 5.61 已经在内存里的记录，每次要的时候算一遍，结果不留下（5.124）。卡片上的个数用 `lately=now`，只读一小时内的，所以那里不显示这些标签。
- **说完了话、命令还在跑的 Codex 也算“正在工作”**（5.62）：以前那条命令被当成已经跑完，写成“做完了”。它什么时候结束，新版另写一行；没有写的，和 Claude Code 没写忙闲时同一个上限（`STILL_GOING`）：一小时没有动静就不再算在工作，命令写“不清楚”，对话按最后一句话算。
- **已知的出入**：Claude Code 自己写着“忙”、但记录里最后一轮已经结束时（例如正在压缩对话），按记录写“做完了”，和工位一样。

### 5.130 让智能体集中看到并管好几家的额度（FR-181）

- **只读工具 `quotas`**（`workspace/quotas.rs`），没有参数，加入 `TOOLS` 和 `FREE_TOOLS`，外部智能体、本程序派出的任务和“问 AI”都能用。
  - **外部智能体在任何文件夹里都能看**（`quotas_outside`，所有者 2026-12-27 定）：额度是使用者自己的，跟项目无关，所以文件夹不在项目列表里、那个项目不允许云端模型时也照样回答，清单里只写“看了订阅额度”，不写项目和文件夹。按了“暂停外部智能体”就拒绝。读取项目内容仍须取得许可（5.140、5.142）。以前带队的智能体开在上一级文件夹里就查不到，没法守住保留线。
  - 每个装在这台电脑上的智能体一条，含 `name` 和 `state`，有读数时附 `read_at` 和 `limits`。每个周期有 `length`、`left_percent`、`lasts`，有模型组时带 `scope`，有未来重置时间时带 `resets_at`（时间使用 RFC 3339 UTC）。工具只给额度读数和保留线。
  - `lasts` 由 `Outlook::lasts` 翻译成 `enough`、`tight`、`runs_out_early`、`used_up`、`unclear`。读不到、没登录、不是订阅、走网关、没有上报、没查过时写明 `state`（`unreadable`、`signed_out`、`not_subscription`、`gateway`、`no_limits`、`unclear`），不写成 0，也不漏掉。
  - 复用 `Workspace::plans(false)` 的缓存、查询锁和到期检查。`Plans::tried` 记下上次尝试的时间。工具最多等 20 秒，有旧读数时可返回 `state: "stale"`、`why`（`old`、`slow` 或 `read_failed`）和 `read_at`。从没查过时返回 `unclear` 和 `never_read`，打开“设置 → AI 服务”的订阅区时会查询未读过的订阅，也可用“重新查询”。派活和已接入的钩子也能触发首次查询（5.141）。
- **给自己留多少**（`domain/plan.rs`、`store/more.rs`）：Claude Code、Codex 和 Antigravity 各设两项，5 小时（默认 10%）和每周（默认 5%），整数 0 到 90，0 表示不留。保留线和只管提醒的 `threshold` 分开。Claude Code 和 Codex 到线后默认暂停派活、续做和已接入的终端命令，可改为只提醒或临时放行到重置（5.141）。Antigravity 显示分组读数，工具开关沿用 MCP 页的 `useAgentTools`。
  - 存在 `plans.more.json`（ADR-0059），`plans.json` 结构不变（只多一个 `antigravity` 键，旧版本照样读得了）；等于默认值时不存，读取时回到默认值。`PUT /plans/{agent}` 接受 `Program`（`claude`、`codex`、`antigravity`），只传改了的字段，越界用 `bad_request` 拒绝。
  - `quotas` 的 5 小时和每周条目带上 `keep` 和 `reached`，其他长度不带。只有未分组、读数有效、保留比例大于零且剩余不超过保留比例时才算到线。Antigravity 目前只有分组读数，按组名填 `scope`。
  - `stops_tasks` 表示当前读数和设置可执行保留线，`stops_terminal` 还要求终端钩子已接上。`allowed_until` 为临时放行的 UTC 时间，没有放行时为 `null`。
- **技能包**的 `references/quota.md` 要求带队和接活的智能体在开工前和每做完一块后查看 `quotas`，估算下一块的用量。收到额度拒绝就停下并交代进度，临时放行由用户在程序里决定（5.141）。

### 5.131 看文件时用 `Ctrl+F` 查找（FR-182）

- **统一登记**：`logic/find.tsx` 的 `FindProvider` 管登记表和快捷键，`useFindable(ref, { slot, fileKey })` 登记可查找区域，`NoFind` 标记没有文字的内容。
- **按位置选最上面的**：有弹窗或侧拉面板时只查最上面那层；没有查找目标时把按键交给浏览器或窗口，看板和终端照常处理自己的 `Ctrl+F`。内容还在加载时，只记各窗口最后一次查找，10 秒内内容就绪便打开并聚焦查找栏，点击、按非修饰键、换页或关弹窗会取消等待。
- **代码编辑器**：`CodeEditor` 以高优先级登记 `kind: 'editor'`。焦点在页面别处按 `Ctrl+F`（macOS `⌘F`）时，调用 `openSearchPanel` 打开它自己的查找栏；焦点已在编辑器里时由它先处理，不触发两次。只读时本来就不显示替换。
- **其余内容**：`features/find/FindBar.tsx` 放在内容区上方，不随内容滚走；用 CSS Custom Highlight API（`::highlight(owo-find)`、`::highlight(owo-find-current)`）高亮，不改 DOM。颜色取 `--p-tag-soft` / `--p-tag` 和 `--p-accent` / `--p-on-accent`，高对比度模式改用 `Mark` / `Highlight` 并给当前匹配加下划线。不支持该接口时退回选区跳转。
- **按块查找和性能**：`lib/textFind.ts` 按行、段落、单元格把文字节点接起来找（跨 `<span>` 也找得到），不同块和 `\n` 之间不接。跳过隐藏、`aria-hidden`、折叠的 `<details>`、按钮、行号和 `+`/`-` 记号。大小写折叠按码点映射回原位置，避免德语 `ß`/`ẞ`、土耳其语 `İ` 和 emoji 错位；正则符号按原样匹配。结果上限 2,000 处，超出写“2,000 处以上”。节点结果按 `MutationObserver` 缓存，大文本延迟 60 毫秒，按 `Enter` / `F3` 先立刻算完再跳。
- **操作和范围**：`Enter` / `F3` 下一处，`Shift+Enter` / `Shift+F3` 上一处，到头折返；`Esc` 在捕获阶段先关查找栏并把焦点还回去，不关弹窗和侧边栏。没找到写“没有找到”，读屏文字延迟播报（`role="status"`）。换文件保留查找栏和关键词；定时刷新或展开内容时尽量停在原处。覆盖文件页（含 Markdown、Word、PowerPoint、表格、压缩包）、改动和历史差异、比较、文件历史、Wiki、GitHub 首页 README、CI 日志。图片、PDF（本次不做）、声音和影片只用 `info` 提示“这里没有能查找的文字”。文件页和差异头部加放大镜按钮。

### 5.132 长文件清单的视图和搜索（FR-184）

- **共用部件**：`features/files/PathList.tsx` 把 `FilesViews` 放在标题右侧，下方是搜索和独立滚动区。列表先显示文件名，再用灰字显示文件夹。行末可以放规则数和操作。目录沿用 `ChangedFolders`、`TreeLine` 和 `buildTree`。提交、比较、任务和其他独立清单共用提交记录的视图记忆。“改动”用同一套行和搜索，保留单独的视图记忆及暂存分组。总数按不同文件路径计，分组标题各列该组的条目数。只暂存一部分的文件在两组都出现，并标明“部分暂存”。
- **搜索和键盘**：超过 8 行显示搜索框。完整路径忽略大小写，每个以空白隔开的词都要匹配。搜索只显示包含结果的文件夹，新结果默认展开，清空后恢复原来的折叠。输入框正在使用时，即使文件减少至 8 项以下也保留。方向键先进入清单，之后由 `useTreeWalk` 走行。搜索框里的 `Enter` 打开第一个匹配文件，只有行末操作的清单则把焦点移到该行。`Esc` 先清空，再交给窗口。没有匹配时播报提示。
- **操作范围**：忽略规则页顶部固定显示本机和全局规则文件，项目规则可搜索。仍在跟踪的文件按所见的整批、文件夹或单行停止跟踪，沿用 `useForget` 的确认。搜索时只处理匹配项，并在批量按钮列出数量。改动页的批量暂存和取消暂存也只处理匹配且可操作的文件，避免改动被搜索藏起来的文件。泄露检查的未读清单只供查看，接管文件夹的首次提交仍按提交按钮上的总数处理。
- **长清单和刷新**：先匹配所有已加载的路径，再由 `useFirst` 从 500 行起逐次显示。滚动区限高，只有“改动”页例外：清单就是那一页的内容，有多少位置用多少，由整页滚动。按路径保留行身份，用 `sameContent` 跳过内容相同的刷新。新数据继续使用现有搜索词和键盘位置。`GET /projects/{id}/ignore` 最多返回 2,000 条仍在跟踪的匹配路径，超过时显示提示。

### 5.133 编辑文字和对话里的代码颜色（FR-185）

- **编辑文字**：两套界面的长文本框复用 `WritingField`。文件的就地编辑继续按路径选语言，完整文件继续用代码编辑器。Markdown 围栏优先用标明的语言，空着就用 `guessLanguage`；行内反引号只给能认出的命令和有明确语法的代码上色。普通文字、标题和列表符号用原色。MCP 的命令按 shell 上色，变量按 `.env` 上色。
- **原生输入**：可编辑内容、滚动、折行、光标、选择、撤销、拼写检查和拖动改高仍由原生控件处理。覆盖层共用输入框的排版，跟随它滚动，读屏只读控件。组字期间、禁用和系统高对比度模式显示原生文字。原有草稿登记随控件保留。
- **对话**：Markdown 正文的围栏和行内代码共用语言判断。终端记录有 `$` 提示符时只给命令和续行上色；输出用原色。卡片原话、对话目标和悬停提示的代码版式随正文一起出现；关系图、时间线和截断摘录行内显示代码，去掉成对的反引号。看板提取未完成事项时，引文保留原来的代码标记，卡片匹配仍用纯文本。
- **开销和不可信内容**：打字沿用 `WHILE_TYPING` 上限；单纯文字不加载语言库。语言库到达前显示普通字色；之后只从原文生成带类名的 `<span>` 和文本节点。

### 5.134 AI 正在写的内容（FR-186）

- **切走不丢**：正在写的内容属于整个页面，不属于某个视图（`logic/writer.ts` 的 `useWriter`，按用途取名，同一个名字同时只有一份）。切到别的视图或项目时接着写，回来看到写到哪了。写提交说明时人不在，写完就存成这个项目的草稿，并提示“……的提交说明写好了”。刷新和自动更新会等它写完。
- **能停**：开始之后，同一个按钮变成“停止”（`features/WriteWithAi.tsx`），从哪儿回来都能按；双击的第二下不算。停止会断开请求，不再计费。没写完的不留，恢复成原来的内容。
- **写提交说明期间**：输入框只读，因为后面的文字会盖掉这时打的字。提交、暂存、取消暂存（全部、文件夹、单个文件、一段、右键菜单）和直接修改已暂存的内容都不能用，指上去写明原因：它描述的正是已暂存的内容，变了就对不上。放弃未暂存的改动不受影响。
- **同样处理的**：冲突的建议也接着写、能停。集成预演里的解释属于那个窗口，关掉就停。“问 AI”切走后也接着写，见 5.136。

### 5.135 同步操作何时可用（FR-187）

- **没有远程仓库**：获取、拉取、推送都禁用，提示「还没有远程仓库，先在 GitHub 页新建或添加一个」。本地提交、储藏和恢复备份照常可用。
- **有远程仓库，分支还没有上游**：拉取禁用，提示「这个分支还没有推送过，先推送一次」。获取可用，已有提交的分支可以第一次推送并设置上游。GitHub 新建 PR 也可先推送再创建。
- **跟踪的分支已删除**：拉取禁用，理由带远程分支名。获取和推送可用。游离 HEAD 可以获取，拉取和分支推送提示先切换到分支；空分支推送提示先提交。标签同步只需要远程仓库和可用的目标。
- **入口**：经典工具栏、玻璃工具栏及「更多同步操作」、侧边栏项目与工作目录右键菜单、分支与备份页的当前分支和标签菜单及标签按钮、新建 PR、发布时需要推送的标签、Wiki 本地提交后的推送、PR 合并后的获取和传输提示中的重试。分组右键菜单和桌面托盘的「全部获取」跳过无远程的项目，全部不可获取时禁用。同步没有独立快捷键。
- **实现与交互**：`logic/syncAvailability.ts` 从状态得出各操作的禁用理由。状态和摘要的 `has_remotes` 来自既有的本地 Git 配置读取，无须联网。两套界面的禁用操作仍可用 Tab 或菜单方向键聚焦，鼠标悬停显示理由，读屏可读到同一说明，点击和键盘激活均被拦截。

### 5.136 “问 AI”切走后接着写（FR-188）

- 一个窗口里，每个项目同时写一份回答，几个项目可以一起写。`logic/chatAnswers.ts` 按 `useFamily().home(project).id` 记住对话、写出的字、查过的地方和还没答复的询问。工作目录共用它们和输入框，但查代码、提议 Git 操作仍在发问的目录。
- 两套界面用 `useSyncExternalStore` 取同一份内容。切到别的项目或视图、关掉面板，都只改变谁在看。发送时记下当时的对话和消息，第一轮写完才有对话编号。和以前一样，写时不能另开对话。之前点过的旧对话这时才读完，或停掉的回答这时才送到，都不再显示。
- 面板没显示时，写好提示一次。要用工具时等用户同意或拒绝，每个询问编号只提醒一次。点“查看对话”回到原工作目录的对话，目录不在了就回主项目。服务的 `workspace/chats/questions.rs` 没有等待时限，断开或服务退出后询问作废。
- 停止或出错，问题放回原项目的 `question:<项目编号>`，有新输入就保留新输入。人不在时，出错提示带项目名。
- 点“停止”、移除项目、收回 AI 许可、关窗口或重新加载都会断开请求。改成只准本地模型时，只停云端回答。服务在 `model` 事件里说明这个模型实际在哪运行，本地转到云端也算云端。写到一半和等同意时都用 `keepsText` 登记，更新前照常提醒。

### 5.137 终端程序的发现和启动（FR-189）

- 扫描只读取文件和服务的环境。Windows 从系统目录找 Windows PowerShell 和 cmd，从绝对 PATH 和 Program Files 找 PowerShell 7，从 Git 安装目录的 `bin` 找 Git Bash，并识别 PATH 里的 Nushell。WSL 不在清单内。Linux 和 macOS 读取 `/etc/shells`、`SHELL` 和绝对 PATH，检查文件是否有执行位，按真实文件和程序名去重，略过受限和禁止登录的 shell。
- 忽略相对 PATH、当前目录和项目及工作目录中的程序，也检查符号链接目标。浏览器只发送清单编号，服务打开前重新扫描并用完整路径启动。保存的编号存在 `settings.terminal.json`。1.0.0 已经严格读取 `settings.more.json`，终端偏好使用自己的补充文件。编号按程序名生成，增删其他程序时保持原编号。
- 跟随系统沿用原来的启动方式。Windows 用 Windows PowerShell，Linux 和 macOS 用 `SHELL`，找不到时用 `/bin/sh`。如原来一样，macOS 以 `-l` 启动，Linux 不加参数。明确选用时，Git Bash 用 `--login -i` 并设置 `CHERE_INVOKING=1`，cmd 直接启动，PowerShell 7 用 `-NoLogo`，fish 和 Nushell 用 `--login`。
- Windows 的 ConPTY 通道传 UTF‑8，传统 Windows 程序仍按自身代码页处理窄字符。明确选择的 Unix shell 和 Git Bash 在需要时得到仅本次生效的 UTF‑8 字符区域设置。参见 [ConPTY](https://learn.microsoft.com/en-us/windows/console/pseudoconsoles)、[fish](https://fishshell.com/docs/current/cmds/fish.html) 与 [Nushell](https://www.nushell.sh/book/configuration.html#nu-flags)。

### 5.138 任务并进看板（FR-197）

- 导航里的“看板”下依次是卡片、任务、对话、工位。任务沿用左清单、右详情，首个任务用整页表单。
- 切换条在看板读取中、读取失败或等待对话许可时仍可用。任务用自己的项目许可，打开任务时暂停卡片、对话和工位的请求。
- 看板和任务旁的橙色数，来自同一份项目任务清单，只数等待回复或验收的任务。数量为零时隐藏，读屏软件读出含义。打开看板沿用任务清单的刷新，切走后由页面重新可见、侧栏灯变化或项目更新触发读取。
- 用户选择的起点按所属项目存在 `owo-board-part:<id>`。来自外部的跳转只定位这一次，旧的 `tasks` 跳转也落到任务子页。任务草稿按项目保留。
- 切换条在两栏上方，放不下可横拖。“读取自”站在右边，空间不足时另起一行。任务子页使用相同的切换条。

### 5.139 设置里的反馈（FR-198）

- 两套界面都在“关于”之前放“反馈”，“关于”也有入口。沿用 GitHub 账号状态。没登录或发布时账号失效，打开登录提示，跳到“提交签名”里的 GitHub 登录区，也可发邮件或复制邮箱。
- 问题、新功能、文档和其他各有固定英文小标题。切换类型保留标题和各栏草稿。可附上版本、构建号、服务运行的系统和架构、界面和语言。填写前说明发布账号和公开仓库。预览默认显示排版后的标题和正文，可切换到 Markdown 原文，两个视图都包含勾选的系统信息。
- `domain/feedback.rs` 为预览和提交生成同一份 Issue，用现有密钥扫描规则校验。每个字段分别校验，标题最多 240 字，每个正文栏最多 8000 字。错误只指出字段，标题和正文不进日志。
- 引擎发布前核对 GitHub 账号，用与加星相同的仓库常量。发布尝试附上 `bug`、`enhancement`、`documentation` 或 `question` 标签。GitHub 会丢掉没有推送权限的账号所附标签，前三类标题分别带 `[Bug]`、`[Feature]`、`[Docs]`。
- 收到成功答复后清空草稿并给 Issue 链接。失败时保留草稿，送达未知时给本项目的 Issue 列表，等待用户核对。页面和引擎都不自动重发。

### 5.140 项目读代码许可（FR-199）

- 外部智能体的 `project_status`、`preview_integration`、`conflicts`、`board`、`ci_runs`、`ci_log`、`commits`、`show_commit`、`line_history`、`disk_usage`、`request_git` 都先检查项目的 `ai_policy`。`talks`、`talk` 和 `ask_talk` 也要读许可，另见 5.142。`quotas` 与项目无关。暂停外部智能体时全部拒绝。项目只允许本地模型时直接拒绝读代码。已经禁止的 Git 申请不能借此再弹窗。
- `ai_policy` 默认为 `ask`。按智能体启动时所在的文件夹确定项目，工作树跟随所属项目，单独列出的子模块用自己的许可。获准前不运行工具或预演，不向智能体返回仓库信息或 Git 报错。获准后重新核对文件夹归属、暂停和许可，再处理原调用。`request_git` 此时才开始原有的预演和命令确认。
- 读许可和 Git 申请共用 `Requests` 的变更通知、`Deadline` 的双时钟等待和系统通知。每个项目一问，共用窗口取仍在等待的调用中最早的截止时间。一次调用里的读许可和后续询问共用一个截止时间，按 `patience_with` 比工具时限早 10 秒，最短 1 秒、最长 600 秒。未读到时限时，认出的 Claude Code 等 600 秒，Antigravity 等 170 秒，Codex 和未识别的调用方等 50 秒。到期撤下询问，向智能体和访问清单说明申请已过期（`request_over`）。每个调用单独撤回，最后一个断开就关掉。暂停、移走项目、服务退出都唤醒等待者。系统通知只点名智能体和项目，页面显示经 `Visitor` 整理的所有自报名称，注明未经核实。工位“要你处理”和项目列表能重新打开询问，两种都列，Git 申请也算上项目的其他工作目录；已经同意、正在执行的不列（`waitingIn`）。
- 页面从 `GET /agents/requests` 的 `reads` 读取申请，通过带登录令牌的 `POST /agents/reads/{id}` 提交 `decision: "allow" | "local_only" | "no"`。按仍有效的申请编号回答，允许或只用本地只改该项目的 `ai_policy`，在项目设置等处保存这两项也立即唤醒全部等待者。默认聚焦“这次不允许”，选择它或超时都保留 `ask`，按项目编号和自报名（未命名也算一种）在内存中静默一小时，重启清空。给智能体的回答提醒不要重复要求，可请用户到设置修改。
- 添加项目完成后，只问本批新列出且仍为 `ask` 的项目。接管与打开子模块对照添加前的列表，其余入口用 `known`。自动窗口等已有窗口关掉，单项可推迟，多项在一张滚动清单上分别选，保存前重新读许可。无需修改旧设置文件。
- 两套界面的“设置 → 许可”都在“看板”下方。按名称筛选，读许可待定的在前，其次是还要询问任务许可的项目。读许可和派活许可与项目设置共用 `ai_policy` 和 `agent_policy`，只用本地时仅可派给经核对的本机模型。对话分享在同一页单独管理（5.142）。Ctrl+K、AI 服务及拒绝提示都可跳转。

### 5.141 留给自己的订阅额度（FR-202）

本节更新 5.130 中关于保留线和技能包的约定。

- **读数与判定**。沿用 `Plans::learn`、已有的查询锁和重试间隔。服务每轮检查 Claude Code 和 Codex 后等待 30 秒。常规查询间隔为 10 分钟，某个未分组额度距线不足 5 个百分点，或预测是 `tight`、`short`、`empty`，就只把这一家的查询间隔缩短到约 2 分钟。首次读取由用户查订阅、派任务或已经接上的终端钩子触发。预测只改变读取间隔。是否到线只用 `Plan::reached`，只算未限定模型的 5 小时和每周额度，剩余小于等于保留比例且比例大于零。用本次登录状态和各窗口的读数时间核对，失败、未登录、网关、非订阅、已满 10 分钟、重置时刻未知或已过均不拦。Codex 更新一个窗口并不会刷新另一个。沿用预测轨迹保存的本期重置时刻，避免几秒漂移重复提醒。两种同时到线先显示较早重置的那种，到时重新判断。
- **任务**。首次派活需要时先查这一家，在建立工作目录前拒绝，续做和检查失败后的下一轮也要查。进行中只记录读数，等 `End::Done` 再停，不撤回正在写的文件或等待答复的操作。到线后保存原对话，状态用已有的 `stopped`，末步 `problem` 写 `agent_reserve_reached` 和重置时刻。重置或放行后由用户接着说，不自动发起下一次模型请求。用户自己用同一订阅登录 ChatGPT 问 AI 时只提醒。
- **外部命令**。不改 `follow/entry/hold.rs`。安装前展示原条目，接上、更新、断开和卸载都走 5.126。没有项目开着 Git 询问也可检查额度。有钩子接上且至少一家到线需要停时，才在数据目录写 `reserve-gate.json`，按智能体分开存端口、两把独立钥匙和有效期，最迟在读数过期或重置时失效。钩子找不到有效条目就按原流程走，不为额度联网。找到时用该家的钥匙问 `GET /agents/holds`，命令不出钩子。只有服务证明相符且复查后仍给出拒绝理由才拦，服务不在、超时、证明不符、文件过期都不影响原 Git 流程。额度钥匙不能申请 Git。程序内任务单独标明，自身按轮次处理。
- **启动别家**。程序名和参数只从 `git_command/inline` 现有的读法取得，`Program` 从 `workspace/programs.rs` 移到 `domain/programs.rs` 供两层共用。识别 `claude -p`、`--print`、`--resume`、`codex exec`、`e`、`resume` 和 `agy -p`，包括 `env`、`nohup` 和 `bash -c` 包住的调用。只启动别家时，只核对被启动方，调用方装了钩子就能查，目标方无需安装。多次调用同一家只查一次，夹带其他操作仍查调用方。程序内任务的终端启动别家也查目标。参数里的举例、注释和字面文本不算，藏在脚本里的命令不保证能识别。Antigravity 目前只有分组读数，不能据此拒绝启动。
- **能拦到哪一步**。核对 [Claude Code 的 JSON 输出](https://code.claude.com/docs/en/hooks#json-output) 和 [Codex 的 PreToolUse](https://learn.chatgpt.com/docs/hooks#pretooluse)（2026-12-28）。两者都用 `permissionDecision: "deny"` 和 `permissionDecisionReason`。Claude 的 `continue: false` 在权限拒绝时无法保证结束本轮，单用也不能保证拒绝工具。Codex 的这个事件不支持 `continue` 或 `stopReason`，带上反会让命令照跑。因而只能拒绝本次终端调用，智能体仍可能继续回答或使用其他工具。Antigravity 没有这个钩子。用 `git_command/inline` 认整行，只有只读 Git、`git add` 和 `git commit` 可收尾，依然接受 Git 询问。夹有其他命令或读不清就不给收尾例外。
- **提醒和许可**。原百分比仍在 `plans.more.json`，新增的只提醒选择、放行期限、通知和看过的记录单放 `reserves.json`（ADR-0061）。系统按一家、周期种类、重置时刻提醒一次，页面提示按相同规则去重，读数失效后页面也解除限制。工位“要你处理”保留到答复。点“知道了”用 `PUT /plans/{agent}` 的 `seen_reset` 只记看过。“继续用”同时送 `allow_until_reset: true`，到显示的重置时刻放行这一家，设置里可以用 `allow_until_reset: false` 收回。`stop_at_reserve` 控制是否执行保留线，Claude Code 和 Codex 默认开启。只提醒不影响 Git 询问。额度日志只记哪一家、哪种额度、停或放行。
- **技能包与工具**。`quotas` 说明哪些地方会拦和临时放行期限。每个接活的智能体都要估算下一块的用量，自己查读数，收到额度拒绝就停在完整一步，保存并说明进度，不得换工具、模型、子代理或服务商绕过。只有本对话里用户本人的话能改变约定，用过设置的线要由用户在程序里点“继续用”。不自行启动另一家或翻阅对方对话记录。用户请它看另一个智能体的对话时，用 `talks` 和 `talk`（5.142）。用户请它去问一句且已有对话没有答案时，用 `ask_talk`；启动副本前检查被问方的保留额度，到线就返回 `ask_quota_kept`。

### 5.142 同项目的智能体互看对话、互相问一句（FR-203）

本节更新 5.41 的工具清单和 5.141 的技能包用法。见 [ADR-0078](adr/0078-share-conversations-with-consent.md) 和 [ADR-0080](adr/0080-ask-on-a-copy-without-tools.md)。

- **范围**。外部智能体和本程序派出的任务都能用 `talks`、`talk`、`ask_talk`。工具清单不带项目数据。先查暂停、项目归属、是否只用本地、能否读这个来源，再查 5.140 的读代码许可。来源没开就返回 `talk_read_off`。只看本项目及工作目录，含归档，不含子模块、内层仓库和垃圾桶。
- **上一级**。只有用户明确勾选加入上一级的对话，才包括直接在上一级打开的对话。按真实路径检查。上一级属于其他项目或其工作目录时不能借用。兄弟目录不算。从上一级调用时，那里本身是已列项目就用它。否则只看勾选了它的项目，没有就拒绝，只有一个就用它。多个时用 `project` 指定名称或编号。选不出就报 `which_project`，只列勾选过的项目名。不能借此跨项目。
- **先看**。`talks` 按最后活动时间倒序列出最多 50 项，另给剩余数。每项给出编号、来源、标题、状态、更新时间和预计重读量 `context_tokens`。只用计算状态时已读到的数字。标题最多 120 个字符，没有就留空。列表不另问互看。`talk` 用来源和编号读正文。只给用户和智能体说的话。每页最多 10 轮、16,000 字节。传回 `before` 向前翻，长消息可分段。详见[接口说明](API.md)。
- **看和问共用一项许可**。默认 `first`，第一次弹窗。右侧的主按钮“允许这个项目”让项目以后都可以互看互问（`ask`），左边的“只这一次”保留原设置。用户也可以拒绝。`each` 每次都弹窗，只能放行这次或拒绝。旧许可 `read` 只省去互看询问，首次提问仍弹窗。项目单独设置优先，取消单独设置就跟随全局。只有登录后的页面能改变决定。两套界面都在“设置 → 许可”里管理。
- **临时放行**。互看按项目、请求方、连接、来源和对话编号合并。只在该连接内有效，任务以运行这一轮为界。`each` 只管本次。提问永远只放行这一句。只有能确认归属的任务读自己的对话时才免互看询问。自报名不能证明身份。任务不能问自己的对话。
- **再问**。工具说明和技能包提醒智能体先用 `talk` 看最近几轮。记录里没有答案才问，一次说全。程序不强制。每问一句，副本都要重读整段对话，花被问方的额度。`ask_talk` 传 1 到 4,000 个字符的问题。用原来的模型在临时副本上答一句。只用已知内容，不改原记录。关掉工具、钩子和 MCP。尝试调用工具或请求许可就终止。Claude Code 在原目录里启动，目录不在就报错。Claude Code 先核对版本、权限和 MCP 清单。Codex 用临时线程。先检查遥测策略，再逐页确认所有 MCP 服务器已禁用且没有工具。它仍可能向用户提问。遇到这种请求也终止。Antigravity 可以问，不能被问。三个工具的回答都标明引用，遮密钥，标出不可见字符。提问时也先遮密钥。回答超过 16,000 字节就截断并写明。
- **谁付钱**。按 5.141 检查被问方的保留额度，等用户同意后再查一次。发出问题前，由副本自己核对账号和最新额度。Codex 总会报出 `chatgpt_base_url`，没改过时就是官方地址，只有换成别的才算网关。到线就停。订阅账号或计费条件有变就停下，重新取得许可。此时还没保存用户刚选的项目许可，也不会放行其他申请。使用 API 密钥、网关或订阅以外的 credits 时每次都问。不确定也每次问。窗口写明问题、付款方式和预计重读量 `talk_tokens`。它和清单里的 `context_tokens` 都取最近一次请求的输入，含缓存读写。只算一次，不含输出。压缩后只取新的读数。读不出来用 `null`。即使设为 `ask`，也只有确认用订阅才免问。
- **等待和停止**。沿用读许可清单、通知和断开撤回。通知只用已知的智能体名称。放行并核实归属前不透露对话是否存在或忙碌。互看或提问遭拒、超时后，同名请求方在本项目一小时内不再弹这类窗口。读正文沿用 5.140 的截止时间。提问总共最多 590 秒，最后 180 秒留给回答。断开、超时、用户按停止或收回许可，进程一起结束。取消加入上一级时也停止。交回内容前再查权限和目录归属。每个对话同时最多问一句，全程序最多两句。每项目最近一小时最多启动 10 次。明确没启动的不算。已经发出但来不及确认的保留次数。重启和清空记录都不会重置次数。
- **记录**。先写入提问记录，写不进就不启动。只在这里保留遮过密钥的问题和回答。保存提问时的 `talk_tokens`。旧记录缺这一项时显示未知。日志不写标题、问题、回答、提示词和命令参数。用量按任务记一次。Codex 只记建好副本后新增的用量。中断时记已知用量。副本不写对话记录，外面的对话用量不会再数一遍。费用查不到用 `null`。只有服务启动并锁住数据目录后，才把未结束的标为停止，清除已移走项目的记录。每次保存清除过期记录。文件损坏或超过 4 MiB 就改名保留。这个项目暂停提问一小时，其他项目照常。

### 5.143 预演少复制文件并可选临时目录（FR-204，待做）

需要文件副本的预演由 `git/rehearse/stage.rs` 在系统临时目录建副本。超过 30,000 个文件时跳过这类预演。将来会让可省略副本的操作少写文件，并能在设置里选临时目录。验收条件见 [待办](TODO.md)。

### 5.144 任务使用其他模型的本机转发（FR-205）

[ADR-0079](adr/0079-tasks-for-other-models-through-a-relay.md)。两套界面共用来源面板。来源和模型各自可搜索，展开过的清单留在面板里。来源清单独立滚动，运行位置和计费方式占一行，放不下时悬停看全文。停用的选项带原因。面板底部常驻“添加提供商”，键盘可从搜索框移到这里。点开后进入“设置 → AI 服务”，回来重读清单。

- 新任务始终提供 Claude Code 和 Codex 两组订阅选项。其他来源沿用“问 AI”的 `set_up` 判断。保存过密钥、地址或型号，选为默认提供商，或本次服务运行期间成功读取过 Ollama、LM Studio 的模型清单，都算设好。内置地址、内置型号和删密钥后留下的空记录不算。任务不能用环境变量里的密钥。打开面板不探测端口，也不向在线提供商查询。
- 保留主项目上次派发或重选的来源和型号。查看任务时传 `task`，同时保留这个任务的选择。即使配置被删除，也显示原选择，停用并说明原因。

#### 选择和派发

- `route` 指定提供商和模型。只有 `anthropic` 交给 Claude Code，只接受 Claude 型号。其他提供商交给 Codex。`chatgpt` 继续走订阅，不能填进 `route`。不带 `route` 沿用原有订阅流程。
- 主项目的 `task-models` 给出已知型号、上次派发的选择、可用性和原因、执行程序、付费方式、各档权限、已有的试用结果及上下文。展开一个来源时才向它读取“问 AI”所用的模型清单，并核实模型运行位置。预演 `task-models/preview` 检查许可，列明按量付费、本地免费或计费未知，以及是否要试工具和小窗口提醒。试用、派发、重选、续接都必须传回用户确认的 `seen_route`。凭证覆盖主项目、提供商、协议、地址、模型、密钥、项目许可、任务权限、付费方式和本次是否需要试用。缺失或过期时要求重新预演。确认前不试工具。
- 界面用独立的 `POST /agents/tries` 试工具。服务在向提供商查询元数据之前先核对凭证，再使用核对过的连接试用。测试前确认可能产生的费用，用户可以停止请求；通过后重新预演再派发，失败时按结果提示重试或另选。试过不会用工具的模型仍可选择，点“再试一次”并确认费用后重新试用，通过前不能派发。提供商拒绝了试用的请求（HTTP 400，例如 Ollama 里没有工具的模型）也算这一种：同一个名称以后可能换成会用的版本。只有协议不支持的模型禁选。清单的 `revision` 变化时丢弃旧清单和试用结果。
- 派发时，没试过、超过一天或上次不会用工具就先试。只有完成调用和结果回填才能开始。失败时说明原因。首次试用在建立任务和工作目录前完成。批准、拒绝、Git 预演、检查、重试、采用和撤回沿用任务流程。能改文件的一轮正常回答结束却没有工具成功完成（提问和切换计划不算），记 `failed` 和 `nothing_done`，不给采用，也不启动检查。启动下一轮不清掉标记，直到有效完成。计划档和工具成功但没有改动的任务照旧。
- 派发、接着说、检查失败自动再来时，先核对项目的智能体许可、AI 许可、提供商、协议、地址、模型、密钥编号和密钥内容的指纹、付费方式。变化时拒绝并提示重新选。显式重选来源重新试用或采用有效缓存，换独立目录并清空智能体会话编号，本程序保留任务步骤和改动。不能用改订阅模型的接口切换任务种类。
- 四档依次为计划、手动、自动、完全访问。自动档可直接在任务文件夹里写，超出权限问用户。经转发的 Claude Code 统一启动为 `default`，核对 init 的 permissionMode。服务通过 `--permission-prompt-tool` 回答审批。计划拒绝改动，手动询问，完全访问放行。自动只直接批准任务目录内的文件编辑，逐段检查真实路径，排除父目录、链接和 .git、.claude、.codex。Windows 还要排除重解析点，用系统的 `fsutil hardlink list` 确认现有文件只有一条路径。不能确定时询问用户。只用本机模型时，服务端拒绝完全访问。许可只限制模型请求，不能保证用户的工具或网关不会联网。
- 任务清单、详情、看板卡片和工位显示“模型 · 提供商”。清单和详情直接读取任务内已累计的费用，查清单不扫描账本或重算价格。本地免费，费用无法确定时显示未知。工位通过卡片上的会话编号找到对应任务，未关联到会话工位的任务可从工位页打开。
- 续接输入框用任务已确认的计费方式。试用通过提示和小上下文提醒只在首次派发或换模型时显示。

#### 转发和计量


- 内部入口 `POST /relay/{编号}/v1/responses`、同级的 `messages` 和 `messages/count_tokens` 在页面接口之外，不列入 OpenAPI。沿用服务的本机 Host 和 Origin 检查，只认这一轮的 Bearer 口令。编号和口令分开随机生成，口令固定时间比较。请求最多 64 MiB，同时最多四条流，Responses 每张通行证一条。其他路径和方法返回 404。不重放请求，不记录路径、请求头和正文。
- `Workspace::turn_ticket` 绑定主项目、任务、提供商、地址、协议、模型和密钥编号。请求不能改模型或地址。引擎每次重查，密钥从系统密钥环或程序的私有密钥文件取。拒绝环境变量里的密钥。同时改地址和密钥时，先写密钥，确认能取回，再保存地址。失败时恢复旧密钥。读取连接和修改配置互斥。只改地址仍沿用原密钥。项目要允许智能体，发到云端还要允许 AI。未允许云端时只放行回环地址，拒绝 `:cloud` 和 `-cloud`。本机模型按 `/api/tags` 核实，包含改名的 Ollama 和自定义提供商。只有明确列出且没有远程地址的才算免费，`remote_host` 指向别处的按量计费。无法核实则计费未知。未获云端许可时拒绝不明结果，非 Ollama 的本机网关返回 404 时可以使用，计费仍未知。地址、实际使用的密钥编号或内容、项目许可变动、移除项目、`stop_relay` 和丢掉 `Ticket` 都会撤销口令，连正在等回答的连接一起断开。增删改备用密钥不打断任务。断流、停止和退出服务都撤销通行证，关闭上游并结束进程组。任务停下后可以续接。
- 请求带完整历史、`store=false`、`stream=true`。不接受服务端续接、后台执行和远程压缩。按允许清单重新组装请求，不转发 `client_metadata`、缓存编号和 `x-codex-*`。只保留普通函数。没有确认图片能力时以“图片没有送出。”替代。Chat 把 developer 映成 system，按 `call_id` 配对结果，跳过 reasoning 项，只为同一段历史和整批调用回填 `reasoning_content`，清掉退出历史的记录。关闭并行请求。多个调用按原次序交给 Codex。原生流有最终清单时，逐项核对编号和内容。Chat 接受 `tool_calls`，也兼容 Ollama 的 `stop`。整批参数都收全且是 JSON 对象才交出工具。参数是否符合声明由 Codex 校验。断流、参数错误、缺结束标记发 `response.failed`。
- Claude Code 的 Messages 保留版本、beta 和原始正文，包括思考和签名。替换鉴权头。仅允许绑定的模型和内置 Haiku 小模型，后者只替换顶层型号。支持普通 JSON、流和计数，计数不重复算生成。普通响应取返回的 model，流取 message_start.message.model，按实际型号查价。首次在流前被 429、503 拒绝时允许客户端重试一次。用本轮密钥对请求种类和正文求摘要，按摘要记录待重试次数，计数与生成分开，成功不会清除其他请求的机会。流开始后出错、超长或缺少结束标记就撤销通行证，返回脱敏错误，结束本轮。只有收到累计输出用量才计算总数。
- 每次发给模型的请求走一次 `Ledger::begin`，以实际提供商、密钥编号和模型记账。用量缺失留空，中断也记。任务用 `Feature::Task`，项目统计按实际执行程序归类，同名模型按实际提供商分开。使用账本费用，未知仍为未知。只有可能已经处理的请求才累加到任务的 tokens 和 bill。连接失败和明确拒绝仍记入总账。跳过订阅累计、保留线、账号和额度查询以及 `Ledger::task`。不预留费用。`POST /agents/tries` 由登录后的用户发起，最多两次模型请求，每次最多输出 128 个 token，按 `Feature::Test` 记。不带项目内容。按地址、协议、模型和密钥编号等缓存 24 小时，暂时问不到不缓存。地址、使用中的密钥或模型清单改变时清掉旧结果，迟到的试用结果也丢弃。清单顺序不计。试用也登记临时通行证，查询元数据后和回填结果前都重新核对项目许可、绑定和计费。撤销时中断正在等待的请求。
- 预演、实际试用和开始一轮时向配置的地址查上下文长度。先问 `/api/show`，`parameters` 的 `num_ctx` 优先于 `model_info` 的 `*.context_length`。再问 `/api/v0/models`，先用 `loaded_context_length`，再用 `max_context_length`。最后问 `/v1/models`，依次取 `context_length`、`context_window`、`max_input_tokens`。试用返回 `{ result, context: { tokens, known }, warnings }`。查不到时用 32,768，`known` 为假。低于 16,384 时在 `warnings` 里加 `small_context`。
- `Workspace::codex_home` 在数据文件夹里准备独立目录和本地模型目录。模型目录使用 `support_verbosity`，上下文长度取本轮通行证的 `context.tokens`。关掉更新、遥测、反馈、远程目录和压缩、子智能体、钩子和插件。任务在数据目录 `relay/<会话随机编号>` 里续接，每轮更新配置和口令。命令环境只保留系统必需项和 Git 拦截变量。计划档为 read-only/never，手动为 read-only/on-request，自动为 workspace-write/on-request，审批人都是用户。完全访问沿用 danger-full-access/never，只用本地时拒绝。Codex 0.180.0 不另加 `-c`，保留 unified_exec。启动和续接都带 model 和 modelProvider，回复必须一致，续接还要核对线程。两家都保留本程序的 MCP 和 Git 替身。
- Claude Code 使用独立 `CLAUDE_CONFIG_DIR`，用空的 `--setting-sources`、禁用钩子和 `--strict-mcp-config` 排除项目设置、用户登录和额外 MCP。项目根目录的普通文件 CLAUDE.md 通过 `--append-system-prompt-file` 交给它。地址和临时口令由宿主指定，打开子进程环境清理，关闭非必要流量。检查命令单独构造环境。
- 订阅与转发任务共用每轮独立的 Git 替身目录。替身从上一级目录的私有文件找端口和专用钥匙，只连 127.0.0.1。只读 Git 尽力握手，服务未能证明身份时仍可执行只读命令。写操作必须验证服务，提示沙箱拒绝连接或服务不可用。沿用 5.126 的同一连接证明流程，先凭派生标识问 `GET /agents/holds`，证明正确才提交 `/git-wishes`，回答也要核对证明。命令环境不带 Git 或 MCP 口令。任务内启动的 MCP 桥接另用一把限权钥匙，仍按当前任务检查自问，凭证缺失时拒绝连接。Git 和桥接凭证文件在 `PATH` 指向的文件夹之外，只有本人可读。轮次结束撤销并删除凭证，取消等待。
- 与 5.126 一样，这里没有隔离同一系统用户的进程。项目脚本和钩子仍可读写该用户的文件，包括凭证和服务证明，也能改环境、移除任务标记或绕过替身直接运行 Git。只对信任的项目开放命令执行。
- 订阅和转发任务都按所属主项目执行、查看差异和撤回。原地可写任务在检查模型之前按主项目占位，原地撤回同样占位，防止覆盖进行中的改动。续接显示 `working` 和 `starting: true`，可以停止。启动失败或中途取消退回上一轮。转发任务的独立工作树加 Git 锁，让旧版清理和移动时也会避开。采用、撤回或启动回滚时只解本任务的锁，删除失败时恢复。采用前先查锁。遇到别的锁显示 Git 记录的原因和解锁命令，Git 没有记录加锁人。启动回滚清理失败时保留任务并报告错误，解决后可重试撤回。用户手动删除文件夹后仍按 Git 记录检查子模块的未推送提交和备份，确认后才能撤回。

### 5.145 公开的产品网站（FR-206）

地址 `agent.owoserver.com`，源码在 `website/`，和程序没有共用的代码，也不随程序分发。为什么单独做、为什么不用界面框架，见 [ADR-0082](adr/0082-the-public-site.md)。

- **七幕**：工位、三张卡片、先演练、看板、先问你、现在的样子、下载。一次只显示一幕，`deck.ts` 管翻页（滚轮、触摸、键盘、圆点、网址里的 `#`），比窗口长的一幕先滚到底再翻。三维场景跟着换镜头，位置写在 `scene/shots.ts`，顺序和页面一致。
- **三种语言**：`pages.ts` 在构建时用 `template.html` 和 `texts/*.json` 生成三页，英文在根目录，中文在 `/zh/`，德文在 `/de/`。第一次打开根目录时按浏览器的语言跳转，手动选过的以选的为准。
- **天空和明暗跟着访客电脑的钟**：5 点清晨、8 点白天，用浅色；17 点傍晚、20 点夜里，用深色。颜色写在 `scene/daylight.ts`。手动选过的以选的为准，选择只存在访客的浏览器里。
- **云是体积云**（`scene/clouds.ts`）：先画办公室并留下每一点的远近，再为每个像素沿视线走一遍云，算阳光穿过多少；画得比屏幕小，和前几张混合后才平滑。`stage.ts` 量每张要多久，慢就降一档，共四档。演示页面后面的画面停住，不占显卡。
- **没有显卡、关掉动效**：画不出场景时用同样颜色的渐变，页面照常能读能用。关掉动效后不飞行、不自动轮播，录像由访客自己点。
- **截图和录像是真实的程序**，数据是编的，在 `public/shots/<语言>/`。界面改了就重拍，做法见 [网站的说明](guides/website.md)。
- **动物角色还没做进程序**，首屏写着“开发中”。做好以后改掉这句。
- **不收集任何东西**：没有统计、没有第三方脚本、字体和图片，不用 Cookie。打开时只向外连一次：问 GitHub 的公开接口有多少颗星，不带 Cookie 和来源页面，GitHub 会看到访客的 IP。演示视频在点开以后才从 `service.owoserver.com` 读取。
- **版本号和下载链接**在构建时问 GitHub（`scripts/release.mjs`），发布新版本后和每 6 小时自动重建一次。问不到就不发布，网上留着上一次的。
- **星标**（`stars.ts`）：每次打开网站问一次 GitHub。没有回答，或者同一个 IP 一小时超过 60 次，就用构建时存下的数。指针靠近时星星变成金色，点了弹出彩蛋，再请访客去 GitHub。
- **岛上的东西都能点**（`scene/toys.ts`）：看板洗牌、电脑合上再开、杯子掉下去、抽屉弹开、机柜跑灯、投影放大、轮子加速、书散开，七种零食各归各的主人。每样是一个盒子，指针只和盒子比（`scene/pointing.ts`）。加新摆件：`toys.add`，三种语言各写一句 `toy.<名字>`。这些只是玩的，没有功能藏在里面，键盘和读屏软件不需要。
- **狂欢**（`scene/dance.ts`）：放烟花时大家从桌子旁边绕出来，走到中间跳舞，四种跳法轮换，结束后走回座位。路线写在 `ROUTES`，桌子或零食柜挪了就要改；速度有上限，所以不会瞬移。访客停在首屏时，偶尔也会自己来一场，每次打开最多一次。
- **演示视频**（`cinema.ts`）：和产品页用同一个文件，`/video/agent-zh.mp4` 和 `agent-en.mp4`，德文页放英文版。产品页上改了文件名，这里也要改；放不出来时给出去产品页的链接。
- **颜色**：办公室是灰和蓝，角色各有柔和的颜色，猫头鹰用标志的橙色，保持最显眼。
- **搜索和分享**：每种语言是一页写好的 HTML，带说明、互相指向的语言链接和 `SoftwareApplication` 数据；构建时生成 `sitemap.xml` 和 `robots.txt`，允许全部抓取。分享卡片用 `public/cover-<语言>.jpg`，1200×630，不超过 300 KB，否则 WhatsApp 不显示。
- **里程碑烟花**（`milestones.mjs`、`scene/fireworks.ts`）：每 10 颗小场，50 的倍数中场，100 的倍数大场；到 1000 颗以后每 100 颗一次。先换成夜空，最后拼出数字，再换回来。来过的访客看上次之后新达成的，新访客只看 3 天内达成的，每个只放一次（记在访客的浏览器里）。构建时从网上现有的 `stars.json` 读出上一个里程碑，星标掉下去再回来不重放。关掉动效时只显示一句话。

### 5.146 任务中的命令显示和失败输出（FR-207）

- Codex 0.180.0 的执行项和普通批准请求都用 `shlex 1.3.0` 的 `try_join` 将 argv 拼成一行。相邻参数用一个空格分隔，一个参数可含相邻的单双引号段，空参数是 `''`，含 NUL 时整行变成占位符。执行项还会在 Codex 端遮盖密钥。v2 的 `commandActions` 是读文件、搜索等分类，不能拿来还原 argv。普通请求有 `command` 时才解码，原因字段和网络审批照原文显示。[批准请求](https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/app-server/src/bespoke_event_handling.rs#L727-L745) · [执行项](https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/app-server-protocol/src/protocol/item_builders.rs#L45-L59) · [拼接规则](https://github.com/comex/rust-shlex/blob/1.3.0/src/bytes.rs#L178-L413)
- 只有解码后重新拼接与收到的整行逐字相同，且能明确识别外壳、选项和唯一的脚本参数时，才显示还原后的脚本。批准时分行写出外壳、完整的启动参数和脚本。过程里只占一行，写外壳和脚本，指上去看全部。覆盖 PowerShell 的 `-Command/-c`、cmd 的 `/c`、bash、zsh 和 sh 的 `-c/-lc`。陌生选项、脚本后的参数或不完整的行继续显示原文。显示前遮盖密钥和标出不可见字符。Git 分类、预演和决定是否询问始终使用原始命令。
- Codex 失败时取完成项的 `aggregatedOutput`。Claude Code 的 Bash 和 PowerShell 失败时取 `tool_result` 中的错误文本。两家当前的进程输出都合并了标准输出和标准错误。Codex v2 的输出增量也没有流标记，Claude Bash 结构的 `stderr` 是工具自身的提示。退出码为 0 时，只有来源明确区分了进程的错误输出才保留并显示“查看错误信息”，成功状态照旧。现有两条协议都无法可靠触发这一条，成功的合并输出不保存。[Codex 执行项](https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/app-server-protocol/src/protocol/v2/item.rs#L396-L412) · [Codex 输出增量](https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/app-server-protocol/src/protocol/event_mapping.rs#L456-L466) · [Claude Bash 输出](https://code.claude.com/docs/en/agent-sdk/typescript#bash) · [Claude 命令失败](https://code.claude.com/docs/en/hooks#posttoolusefailure)
- 输出沿用任务检查的密钥遮盖函数，再取最后 4000 个字符。每个任务最多保留最近 32 条带输出的命令，合计至多 128,000 个字符的输出正文，足够保留几轮排错且限制每秒刷新和磁盘用量。每条输出可在过程里点开。日志不写命令输出。
- 用步骤在 `steps` 里的零基序号关联显示和输出。这个文件读不懂时照样打开任务，只是少了这些说明。1.0.0 对任务主文件和已有 `MoreOfTask` 都严格解码，因此新增数据只写次级目录里的 `<任务 id>.commands.json`。订阅任务用 `tasks.more/<项目 id>/`，转发任务用 `routed-tasks.more/<项目 id>/`。停止、重启和续做以后仍可读，删除任务时一并删除。

### 5.147 Windows 双击安装（FR-208）

取舍见 [ADR-0083](adr/0083-windows-setup.md)。

- **双击安装**：x64 安装程序使用当前用户权限，按系统语言显示简体中文、英文或德文，自动开始并显示进度。用临时文件夹解包，启动 `owo-git-agent-start.exe install --shell`，等待它退出，结束时清理解包文件。命令成功后从安装目录打开程序，命令失败由启动器说明。`/SILENT` 和 `/VERYSILENT` 可供自动化使用。
- **覆盖安装**：先检查已有服务是否在忙，有未完成的工作就说明原因。用过解压版时，新旧窗口共用桌面数据和单实例锁，因此安装时也能请求它退出。装回较低的版本前由安装程序询问，默认保留当前版本。
- **系统设置**：`install` 在 `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\owo-git-agent` 写入带 `(Community)` 的名称、版本、图标和指向启动器的卸载命令。登记失败会提醒，安装仍可完成。文件夹仍叫 `OwO! Git Agent`。
- **发布**：Inno Setup 7.1.1 经 SHA-256 校验后用于打包。安装程序是 `owo-git-agent-v<版本>-windows-setup.exe`，压缩包继续发布并供自动更新使用。网站优先采用同版本的安装程序，缺少时使用该版本的 Windows ZIP。
- **验收**：Windows CI 检查全新安装、覆盖正在运行的版本和通过登记命令卸载，记录黑窗口及卸载后留下的数据。浏览器下载后的 SmartScreen、Smart App Control、Defender、Windows Terminal 和慢电脑上的表现需要 Windows 11 真机验收。

### 5.148 “问 AI”的上下文占用（FR-209）

- **读数**：一次回答可能发几次请求。进度事件逐轮更新，回答完成后只存最后一个请求。总数是未缓存输入、缓存读、缓存写和输出之和。最后一轮没有用量就不存新的读数。停止或失败时界面恢复上一次保存的读数。
- **细分**：有同一模型的可比读数时，最后一轮与第一轮输入的差是“查到的内容”。对话起初的输入是“说明、工具和第一个问题”。本次第一轮比那个输入多出的量加最后一轮输出，是“之前的话和回答”。换过模型、漏发较早的消息或差值为负时，无法分开的量归入“其他”。各项之和等于总数。
- **保存**：第三个文件 `chats.context/<项目 id>/<对话 id>.json` 先于对话写入，附带读数所用模型、保存后应有的消息数和本次没再发的条数。比对消息数后才显示，读不懂也照样打开和继续回答。1.0.0 可以继续读取原对话和工具原因。移除项目时和对话一起保留，永久删除对话时一并删除。
- **上限**：用户填写的数按提供商和模型保存，可清除。各接口查询与提问分开，最多等 3 秒，失败当作未知。云端查询结果留在内存 10 分钟，本地在每次回答后重新问。只访问已配置提供商，项目只许本地时不查询云端。派任务沿用自己的长度规则。
- **界面**：模型旁显示进度条和百分比，未知上限时显示用量。悬停或用按钮打开明细，可用键盘操作。80% 起橙色、95% 起红色，提供“开新对话”，草稿跟随原有规则。清单和当前对话都用当前所选模型的上限。换模型后重新算比例，明细保留原读数的模型。Ollama 可能无提示地丢掉前面的内容，所以应在快满时及时提醒。

各家可查询的字段（2026-12-30 核对）：

| 提供商 | 接口 | 字段 |
| --- | --- | --- |
| Anthropic | `GET /v1/models/{id}` | `max_input_tokens` |
| OpenAI API、ChatGPT、Gemini 兼容接口、智谱、通义 | 无 | 未知 |
| DeepSeek | `GET /models` | `data[].context_window` |
| OpenRouter | `GET /models` | `data[].top_provider.context_length`，没有再读 `data[].context_length` |
| Mistral | `GET /models` | `data[].max_context_length` |
| Moonshot、xAI | `GET /models` | `data[].context_length` |
| llama.cpp | 根路径 `GET /props`、`GET /models`、`GET /v1/models` | 依次读 `default_generation_settings.n_ctx`、`data[].context_length`、`meta.n_ctx`。跳过 0，不发会触发加载的 `?model=`，不读 `meta.n_ctx_train` |
| LM Studio | `GET /api/v1/models`，旧版 `GET /api/v0/models` | `models[].loaded_instances[].config.context_length` 或 `loaded_context_length`，不读 `max_context_length` |
| Ollama | `GET /api/ps`，未加载时 `POST /api/show` | `models[].context_length`，没加载时依次读 `serving_context_length`、`num_ctx`，不读 `model_info.*.context_length` |

自定义提供商和其他不用密钥的网关，填的是本地地址时依次按 llama.cpp、LM Studio、Ollama 去问，是云端地址就不问。本地只认现在可用的长度。字段缺失、为空或为 0 时按未知处理，支持的后备字段仍可使用。

### 5.149 一次写几件，照先后派给智能体（FR-190）

取舍见 [ADR-0084](adr/0084-items-wait-for-the-merge.md)。这里是引擎和接口，页面还没有。

- **一组**：最多 8 件，存在 `batches/<项目 id>.json`。每件有不变的编号，换次序、删别的都不会让先后指错。权限按组选，只有 `manual` 和 `auto`；默认不能推送，每件都有自己的工作树。
- **先后**：用户排的不能绕圈，也不能指向没有的件。勾掉或删掉一件时，等它的改为等它所等的。“会改哪些文件”重叠、又没有先后的两件，由程序排出先后：已经开始的在前，其余按清单次序。只给还没开始的排，已经开始的不再等谁。同一个文件、上级文件夹都算重叠，`src/*.ts` 当作整个 `src`，不分大小写。这种先后不写进清单，接口另放在 `behind`，带着是哪个路径。
- **一件怎样了**：每次从它的任务推出来，不另存。没开始的有 `open`、`queued`（等空位）、`waits`（等别的件）、`merge`（等的都采用了，项目里还没有）、`paused`（项目停在 `task/…` 分支上，或者合并、变基做到一半）；开始以后有 `working`、`yours`（等回答或等看结果）、`taken`（采用了，还没进项目）、`done`；`held` 要用户决定，并写明原因：前面的或自己的任务停止、失败、被撤回、从列表删除，没能开始的错误码，用户按了停下，程序关过。
- **采用不等于合进来**：采用只把改动提交到任务自己的分支。采用时把分支末端的提交记进清单，之后分支删了也认得。这个提交在项目现在的 HEAD 里，才算完成。没有改动的，采用就算。压缩合并、变基以后编号变了，认不出，不猜，停在 `merge`；用户可以单独开始后面那件。找不到分支末端时采用照样成功，后面的等用户开始。
- **隔着的也要等**：3 等 2、2 等 1 时，3 也等 1。用户单独做完了 2，或者 2 没有改动、项目又切到没有 1 的分支，3 都不开始。因此压缩合并过的 1 也会挡住 3。
- **从哪里起步**：项目现在的 HEAD。自动开始的，拿到仓库的锁以后先核对它要的提交都在、项目没有停在 `task/…` 分支或做到一半的操作里；工作树建好以后，从新文件夹的 HEAD 再核对一次，因为用户能在终端里正好切走。不对就收回工作树，接着等。它要哪些提交，在标为“正在开始”之前算好。单独开始的一件都不查。
- **怎样开始**：走 `begin_task` 同一条路，许可、保留额度、模型、预演和拦 Git 都一样。按“开始”时定下每件的模型和档位，之后改了默认也不受影响。API 和本地模型记下用户同意过的预演凭证，外加“不用再试”的那一种；凭证变了就停下。额度读不到时不自动开始，单独开始的照普通任务办。
- **检查命令**：标为“建议的”，要用户在开始时把看到的那条原样带回，才会运行。同一条命令不能改称是用户写的；换了命令要重新看。
- **往下走**：任务一轮结束、采用、撤回以后马上看一次。有件在等合并或 `paused` 时每 4 秒看一次，读写文件出错时也按这个间隔再试，其他时候完全不看。窗口关着也一样。同时工作的不超过这一组的上限（1 到 5，默认 3），等看结果的不占位。一件没能开始，只停它自己和等它的，不重试。
- **只派一次**：先在文件里写“正在开始”，再建任务。文件的锁只在读写文件时拿着，不等 Git 和智能体。两个窗口同时按，第二个看到的已经是“正在开始”。任务建好了却写不进文件（硬盘满了），编号先留在内存里，谁读清单都看得到，写得进时再补上。
- **程序关过**：第一次读到文件时，进行中的组改为 `interrupted`，用户点了才接着做。写着“正在开始”却没有任务的，报 `batch_start_unknown`，由用户看一眼任务列表再决定：“全部开始”会跳过它，改了内容也一样，只能单独开始。
- **改清单**：带上看到的 `version`，对不上返回 `file_changed`。已经有任务的件不能改内容，只能换位置。开始以后才加的、改过的，再按一次开始才算数。任务撤回或从列表删除以后，可以改，也可以重新开始。
- **停下和删除**：停下会停掉在做的，不开新的，采用过的不动。正在开始的那件，建好以后马上停。写不进文件也先停，再报错。删除只删清单，在做的接着做；正在开始的那件不要了，建好也马上停。任务两轮之间没有智能体和检查时，停下记在 `stop_requested`，下一轮不再开始；普通任务也一样。
- **给人看的字**：`shown` 里的看不见的字符有标记，密钥已遮住；`item` 是原文，用来编辑。日志只写编号和错误码。

## 6. 数据

JSON 文件，结构都是 `{ "schema_version": 1, "content": … }`，先写临时文件再改名。文件损坏、版本更新或含有不认识的字段时报错并保持原样，不会用默认值覆盖。以后改结构时提高版本号，读取时把旧版本转换成新版本。

| 文件 | 内容 |
| --- | --- |
| `projects.json` | 项目：id（路径的指纹）、路径、名称、分组、置顶、AI 许可、智能体的许可、logo 的选择、wiki 的文件夹、“问 AI”用的模型、任务后的检查、要不要通用技能包 |
| `settings.json`、`projects.json`、`plans.json`、`tasks/` 旁边的 `*.more.json` 和 `tasks.more/` | 0.1.0 之后多出来的内容，见 [ADR-0059](adr/0059-keep-new-content-in-second-files.md)：智能体的模型（全局的和每个项目的）、订阅以外的 credits、5 小时和每周额度留给用户的百分比、任务的思考档位和实际用的模型。少了它们，第一个文件照样能读。权限和保留同第一个 |
| `routed-tasks/<主项目 id>/<任务 id>.json`、`task-models/<主项目 id>.json` | 任务和绑定一次原子保存。上次选择另存，订阅记为空。加入转发功能以前的程序看不到这类任务。续做时沿用原来的来源。移除项目后和原有任务一样保留 |
| `settings.asking.json` | 互看互问的全局档位和项目单独选择。旧文件 `settings.sharing.json` 只同步能安全表示的互看许可，不加字段。缺新文件时旧放行只算 `read`，其余用 `first`。写到一半按较严的处理 |
| `asks/<项目 id>.json` | 只有本人可读。谁问哪个对话、遮过密钥的问答、起止时间、状态、错误、token、付款方式和费用。最多 100 条、30 天。另记最近一小时的启动时间 |
| `settings.json` | 界面、主题、动效、语言、提交说明语言、获取间隔、默认提供商、默认智能体、哪些 Git 操作要预演、改动是否先确认、引导是否看过、允许读取谁的对话、关闭窗口的方式、四种系统通知、是否在后台查历史里的密钥、有新版本时怎么做、要不要按项目询问技能包 |
| `providers.json` | 每个提供商的地址和模型、自定义网关的名字、各个密钥的别名、正在使用哪一个 |
| `mcp.json` | 用户添加的 MCP 服务器：名称、命令或地址、是否使用、不再询问的工具 |
| `mcp.more.json` | 同不同意问 MCP 目录；来自市场的服务器的来历：目录里的名称、版本、有没有运行过、这个版本下载过没有、填过哪些项（不含内容）、目录自己写的变量值、放行的项目（5.120） |
| `outside-agents.json` | 外部的智能体是不是暂停了、要不要提示（5.74），哪个智能体在哪个项目不能再申请（5.77）。它们做过什么、正在等的申请只在内存里 |
| `followed.json` | 在哪些项目里跟随外部智能体（5.104）。它们在做什么只在内存里 |
| `ear.json` | 在数据文件夹里：服务的端口，和钩子用的钥匙（5.104）。每次启动都换，退出时删掉 |
| `held.json` | 在哪些项目里先问再让外部智能体用 Git（5.126），和写过哪些设置文件 |
| `gate.json` | 在数据文件夹里：服务的端口和两把钥匙（5.126）。没有项目要问、或服务没开着时没有这个文件 |
| `missed-commands.jsonl` | 在数据文件夹里：没问就运行了的 Git（5.126），一行一条，不含命令。看过就删 |
| `chatgpt.json` | 这台电脑在 OpenAI 那边的编号，上次登录的账号。没有令牌 |
| `star.json` | 有没有给本程序加星、谢过没有、办公室里的星星收起来没有（5.128） |
| `prices.json` | 自己填的模型价格 |
| `quotas.json` | 每个密钥、每个币种的起始额度、临界值和上次查到的余额 |
| `not-secret.json` | 用户标为“不是密钥”的内容：摘要、文件、种类、时间，不含内容本身 |
| `leaks/<项目 id>.json` | 历史里的密钥：摘要、种类、位置、处理结果，以及查到了哪里；不含内容本身。从列表移除项目后，下次启动时删除 |
| `tags/<项目 id>.json` | 服务器上的标签：上次的回答、时间和远程的地址，不含密码。从列表移除项目后，下次启动时删除 |
| `branch-rules/<项目 id>/<时间>-<编号>.json` | 规则集在这里被改掉或删掉之前的原文，每个项目最多 30 份。从列表移除项目后保留 |
| `keys.json` | 没有系统密钥环，或者它不肯收这一条时使用，只有本人可读；包括 GitHub 令牌 |
| `plans.json` | 每个订阅的提醒设置和上次查到的额度 |
| `paces.json` | 每种额度这一期的读数：时间和百分比，重置后清空 |
| `tasks/<项目 id>/<任务 id>.json` | 交给智能体的任务：设置、过程、用量和没通过的检查的最后 4000 个字符，只有本人可读。从列表移除项目后保留 |
| `tasks.more/<项目 id>/<任务 id>.commands.json`、`routed-tasks.more/<项目 id>/<任务 id>.commands.json` | 任务步骤的命令显示和经遮盖的诊断输出，见 5.146。随任务保留和删除 |
| `bin/git`、`bin/turn-*/bin/git` | 任务用的 Git 替身及每轮的链接（Windows 用副本）。只有本轮的 `bin` 加进任务的 `PATH` |
| `batches/<项目 id>.json` | 一次写的几件（5.149）：需求、每一件、先后、定下的模型、对应哪个任务、采用时的提交、没能开始的原因。最多 100 组，只有本人可读。从列表移除项目后保留 |
| `worktrees/<项目 id>/` | 任务自己的文件夹，采用或撤回后删除 |
| `boards/<项目 id>.json` | 看板：卡片、来源对话的编号和摘录、模型的归纳，只有本人可读。结构停在 0.1.0，见 ADR-0033。从列表移除项目后保留 |
| `boards/<项目 id>.more.json` | 看板在 0.1.0 之后多出来的内容，按卡片编号存放：待验收、归档、做完的旧事、手动改的标签和重要程度、规则给的标题和说明、只在别的分支上的卡片、上次读取时的分支、换过几次编号和最近一次的对照、每张卡片读到的那一行、它属于哪一份第一个文件和自己上一次的内容、指定给了哪些对话、上次读到的对话的标题和模型、用户的顺序、AI 建议的顺序、垃圾桶里有什么和哪些放回了看板。少了它看板照样能读。权限和保留同上 |
| `boards/<项目 id>.beyond.json` | 看板的第三个文件（5.122）：有几个文件的对话和它们的旧编号、从哪个对话分出去、垃圾桶里哪些已经说过、每个对话有哪些文件和各多大、哪些旧副本的新对话已经删了、什么时候放回的；还有用户移到垃圾桶的对话、从那里永久删除而卡片还记着的编号、在这里归档或取出的（5.123），改过名的待办文件的旧名称（5.107）。少了它看板照样能读，前几样重新读取一次就补上，垃圾桶里已有的都算说过了；用户移到垃圾桶的会回到看板，归档又跟着桌面版走。权限和保留同上 |
| `wikis/<归属>/<仓库>/` | GitHub 的 wiki，普通的 Git 仓库。从列表移除项目后保留 |
| `chats/<项目 id>/<对话 id>.json` | 和模型的对话，只有本人可读。从列表移除项目后保留 |
| `chats.context/<项目 id>/<对话 id>.json` | 最后一轮的上下文读数、消息数和可比的首次输入。损坏的读数可在下一次回答时重建，随对话保留和删除 |
| `chat-context-limits.json` | 用户填写的上下文上限，按提供商和模型保存 |
| `usage/<年-月>.jsonl` | 每个请求的用量和费用，每行一条，只有本人可读；损坏的行跳过，上一行没写完时先换行，免得下一条也读不出。没有版本号，读取时忽略不认识的字段 |
| `talk-usage/<claude 或 codex>/<年-月>.jsonl` | 在别处进行的对话的用量（5.118）：每行是一个对话的一批回答，有对话的编号、文件夹、项目、程序、模型，和每条回答的编号摘要、时间、token。没有说过的话。只有本人可读，读法同 `usage/`；一直留着，记录被智能体删掉以后也在（ADR-0073），不允许读取时整个文件夹删除 |
| `talk-usage/<claude 或 codex>/read.json`、`talk-usage/tasks.json` | 每份记录（只写路径的摘要）读到了哪里；哪些对话是从这里派出的任务。坏了或没有就重新读一遍，数字不会变多 |
| `credit/<年-月>.jsonl` | 每次查到的余额：时间、服务商、密钥的编号、币种、金额。权限和读法同上 |
| `queue/queue.json` | 正在跑和等着的命令：遮过密钥的一行、项目、分支、时间、进程号，只有本人可读。同一个文件夹里的 `lock` 和 `<编号>.lock` 只用来加锁 |
| `queue/builds.json` | 哪些工作树用过哪个大家都能写的编译目录 |
| `queue/runs/<年-月>.jsonl`、`queue/key` | 每条跑过的命令：摘要、重要程度、等了和跑了多久、结果、写了多少、当时状态的摘要，保留 90 天；算摘要用的密钥。权限和读法同 `usage/` |
| `desktop/`、`window/` | 自己的窗口、浏览器窗口的配置和缓存；大小在 `desktop/shell.json` |
| `update.json` | 上次检查更新的时间和结果，是否提醒过，上次安装是否成功 |
| `updates/` | 只在更新时存在：下载的新版本、旧版本的副本、设置和数据的备份 |
| `skills/` | 通用技能包唯一的一份，各个项目里的链接都指向它 |
| `replaced/` | 用户改过、后来被换掉或移除的通用技能包 |
| `token` | 登录令牌，只有本人可读 |
| `logs/*.jsonl` | 日志 |

## 7. 界面规则

### 7.1 两套共同的

两套界面的信息、用词和按钮的轻重一致。各自用自己的尺寸、颜色和动效变量。

| 动作 | 按钮 |
| --- | --- |
| 本区域最该做的事，如提交、推送、开始、保存、创建、完成合并 | `primary`，最多一个，写动词加对象 |
| 并列的新建、添加、编辑、全部暂存、再试一次 | 普通按钮，图标在前，新建和添加用加号 |
| 展开、清空筛选、显示更多、帮助 | `quiet` |
| 重新读取 | 标题行和工具栏用图标按钮，出错或空状态用普通按钮“再试一次” |
| 复制 | 紧挨内容用图标按钮，单独一项用普通按钮“复制……” |
| 关闭窗口、面板或文件 | 共用的中性 × 图标按钮，保留读屏名称 |
| 删除、移除、丢弃、放弃 | `remove` 红字，确认框里的执行按钮用浅红底 `danger`，菜单项用 `danger: true` |
| 清单里逐行重复的删除、移除、放弃图标 | 平时用中性灰，悬停、键盘聚焦或选中该行时变红 |
| 停止或重跑一次 CI 运行 | `caution` 浅橙底 |
| 取消、返回、关闭 PR 或 issue | 普通或 `quiet`，用中性色或操作色 |

- 由 `web/tests/controls.test.ts` 和 `web/e2e/checks.ts` 检查关闭按钮、主操作和删除确认。“改动”页的操作都要先确认。
- **颜色**只用蓝色表示可以操作、键盘焦点和正在运行。等人处理（包括冲突和等待批准）用橙色，失败和会丢东西用红色，核实过的成功用绿色。其余中性，没把握写灰色“未确认”。进度条统一用运行色，剩余额度另按下文分档。占用空间里的新文件和改动页新增用同一种绿。
- CI、拉取请求、任务和检查命令的结果用 `parts/results.ts` 的 `RESULTS`。取消、跳过和失效用灰色。智能体单步失败后还会换办法，步骤用橙色。
- 操作提示按 `notify` 的 `tone` 从 `MESSAGES` 取图标和颜色。刚开始或没做改动用灰色。玻璃只给图标上色，失败时整条浅红。经典整条用对应的浅底。文字始终用正文色。
- **导航**的互斥选项不超过四个用分段，更多用横线分页。玻璃界面顶栏的视图切换例外：七个也用圆角底色的分段（所有者 2026-12-28 指定）。文字链接用操作色和下划线，外链带 ↗。没有目标的相对地址保留文字和虚线提示。
- **搜索框**在玻璃用胶囊圆角 `--pill`，普通输入框用 `--r1`。经典两者都用 `--radius-sm`。带图标的框在外层画圆角。
- **窗口**只滚动中间内容，标题、分页和底部按钮固定。滚动区底边有分隔线，按钮离底边至少 16px。错误紧跟出错的控件。空状态居中写一句现状，给一个起步动作。
- 展开、增删、切换都用共用的部件过渡，两套界面的动法相同，时长各用自己的（5.125）。
- **程序自己的文字不能选中，内容可以。** 按钮、标题、说明不能选；代码、差异、提交说明、路径、编号、回答、报错和输入框可以，全选时也只选到这些。规则只在 `parts/selection.css`，新的内容加进那里，或者在元素上写 `data-copyable`。能按的东西上的文字一律不能选。
- **滚动条两套相同**，只写在 `parts/scrollbars.css`：细的圆角滑块，没有箭头和轨道，鼠标移上去变粗变深；通道一直是 10px，所以内容不会移位。**侧边栏里的平时隐藏**（所有者指定）：鼠标在边栏里、键盘焦点在边栏里或列表正在滚动时出现，之后淡出；系统要求提高对比度时一直显示。这样的列表写 `data-quiet-bars`。代码编辑器在 shadow root 里，在 `CodeEditor.tsx` 里另写一份同样的。由 `bars.spec` 检查。
- **忙的按钮留住键盘焦点**：它只说自己不能按（`aria-disabled`、`aria-busy`），不用浏览器的 `disabled`，否则焦点会丢，用键盘的人要从页面开头重新按 Tab。按下去什么都不发生，在表单里按 Enter 也不会再发一次。忙完以后没有事可做的按钮（例如刚提交完的“提交”）也一样，焦点离开后才真正禁用。样子和禁用的相同。规则只在 `parts/usePress.ts`，两套界面的按钮都用它，由 `press.test` 和 `busy.spec` 检查。快捷键不经过按钮，所以在 `logic` 里自己先看是不是正忙。
- **开关、勾选框、单选和选文件的框一样**：有时不能用的都写成 `parts/Tick.tsx` 的 `Tick`，保存时写 `busy`，用不了时写 `disabled`。它和按钮共用 `useStay`。浏览器先改了勾再通知页面，所以忙的时候连同改变一起不理，勾会自己回到原样。`tick.test` 会找出自己写了 `disabled` 的 `<input>`，键盘由 `busy.spec` 检查。
- **一直按着的键只算按一次**（`lib/heldKeys.ts`）：焦点留在原处，按住 Enter 就会接着按下去，而那时按钮可能已经从“获取”变成“拉取 1”，或者弹出了询问，焦点正在“同意”上。所以按住时重复的 Enter 和空格都不算数。整个页面只有一处监听，浏览器自带的按钮、链接、菜单项和单行输入框也算在内；多行输入框、终端和用空格滚动页面不受影响。
- **接连出现的询问各有各的按钮**：换一个问题就重新画一遍（`key` 是问题的编号），焦点不会留在上一个问题的“同意”上。AI 要用工具、把代码交给云端、智能体申请 Git 操作都是这样。答过之后，按钮一直是忙的样子，直到问题消失。
- **剩余额度条**按显示的整数百分比分三档：51 以上绿，20 到 50 黄，19 以下红，红色时底槽也带一点红（`lib/quota.ts` 的 `tier`）。工位和用量都以剩余百分比为主，同时显示已用百分比。用量页用竖线标提醒阈值，用斜纹标该周期的保留部分（`features/usage/Plans.tsx`）。旁边的“快用完了”按用户自己设的提醒线出现，与颜色无关。
- 数量的刻度取顶和一半都是整数的数（`lib/contributions.ts` 的 `roundUp`），同一个日期只写一次。
- 橙色标签没有写图标时自动补上三角（`parts/kit.tsx` 的 `iconFor`）：玻璃界面只有图标是橙色，缺了图标就成了灰色。旁边的“失败”“做完”都有底色时，用 `decide`：两套都是浅橙底，例如工位的“等你决定”。
- 列表里的状态标签靠右对齐，标题再长也要完整显示，由 `e2e/checks.ts` 的 `check` 检查。右边还有按钮时，标签单独放在文字和按钮之间，和按钮上下居中，不跟着第一行文字走（`usage.css` 的 `usage-list__end`）。卡片和弹窗的标题行一样，用 `Kit` 的 `mark`，例如服务商名称右边的“云端”“局域网”“本地”（`lib/usage.ts` 的 `runsWhere`；局域网里的模型不收费，也算“只允许本地模型”）；名称太长时先截断名称。
- 状态除颜色外都有文字或图标。会丢东西的操作：确认框默认聚焦“取消”，说明什么会保留，并给出撤销或备份。
- 签名、标签和 skills 的面板写在 `web/src/features`，只写一次；两套界面各自提供按钮、标签和卡片（`parts/kit.tsx` 的 `Kit`）。
- 未签名在列表里不显示，在详情里写明；有问题的签名在列表里就显示。
- 侧边栏上半是项目，下半是当前项目的文件，可以折叠；两者同时可见，所以选中项目就能看到它的文件，也不影响切换项目。
- 视图：改动、历史、分支、看板、Wiki、GitHub；有冲突或打开了文件时各多一个。手机底部放前三个（有冲突时四个），其余在“更多”里。底部的名字始终完整：玻璃界面把数量放在图标右边，长的名字分到更多宽度。
- Wiki 和 GitHub 都是左边目录、右边内容，写在 `web/src/features`，由各界面的 `Kit` 提供分栏、列表和空状态。
- 代码的颜色只有四种，加上次要文字。代码编辑器用各界面的 `--code-*` 变量，其他地方用 `preview.css` 的 `--hl-*`。规则见 5.30。
- 大图的底色几乎不透明，只留一点后面的页面，表示它盖在上面。名称、关闭和缩放是浮在内容上的控件，玻璃界面里用玻璃，经典界面里用浮层的白底和边框。
- 预览和就地编辑写在 `web/src/features`，布局只有一份，颜色和尺寸由两套界面各自的 `preview.css` 提供。图和 PDF 在深色主题下也是白纸，和打印出来一致。
- 看板的标签按重要程度上色，规则见 5.55，变量是 `--p-weight-*` 和 `--p-on-weight-3`，对比度都在 4.5:1 以上。红底白字只给最重要的标签，删除按钮是红字或浅红底，两者不会看混：标签小、不带图标，鼠标停上去只在字下面加线，不换底色；编辑时去掉标签的“×”放在色块外面。
- 看板顶部切换卡片、任务、对话和工位，两处待处理数见 5.138。对话有列表、平铺、关系图和时间线。列表和平铺默认合并各智能体，共用同一套按等待或失败的筛选、排序和按智能体分组。点击对话名打开详情。状态用共用结果色区分正在工作、需要回答和失败。
- 看板的每张卡片都说明来源和理由，点开能看到原话。可能重复时只提醒，不自动合并。没有左右之分，所以占满整宽，按区域宽度排成五栏、三栏、两栏或一栏。拖动之外，在卡片里也能改状态。
- 会改动仓库的操作，确认框里用分组的清单写明会发生什么（`Question` 的 `groups`，`features/Groups.tsx`）。
- **提示只有一个位置**（`parts/OnTop.tsx`，两套界面共用，所有者指定）：右上角，离右边 16px，在标题栏和工具栏下面 8px，宽度取 400px 和窗口宽度减 32px 中较小的一个。工具栏到哪里为止由 `lib/windows.ts` 的 `contentTop` 量出来：玻璃界面看 `data-bars`，经典界面看 `data-content`，所以经典界面的标签页也不会被盖住。最多三条，新的排在旧的下面。显示时位置保持稳定，窗口改变大小、提示将盖住关闭按钮，或者顶栏在提示出现以后换成两行时（`barsChanged`）重新量；上面的一条消失后先留着位置，否则正要点的按钮会往上跑。留着的位置加上显示的满四行时才收起来，免得新的掉到窗口外面（`lib/notices.ts`）。打开弹窗时暂时收起超过 1 秒的提示，关闭后恢复未过期的。新提示放进最上面的弹窗，仍能点“撤销”，遇到关闭按钮就让到它下面。同一个开关的新提示替换旧的。简单成功提示显示 2 秒，说明 4 秒，带按钮或正文的 12 秒。失败写明出错时的项目和操作，手动关闭。展开“详情”时暂停计时。测试用 `e2e/checks.ts` 的 `inItsPlace`，两套界面用同样的数字。
- 按钮下面的菜单用 `parts/Lifted.tsx`，右键菜单用 `features/ContextMenu.tsx`：两者都在浏览器的顶层，并且比提示晚打开，所以不会被提示盖住。弹窗开着时，右键菜单也放进最上面的弹窗里，否则看得见却点不到。
- 可横滚的标签页放不下时排成一行，可以用鼠标左右拖、用手指滑；选中的那个始终在视野里，数字变化或窗口变窄时也不会滚回开头，用户自己拖走之后不拉回来（`parts/useTabRow.ts`）。
- 点弹窗外的空白处等于关闭或“取消”（`parts/useModal.ts`、`lib/beside.ts`）。三种情况不关，只轻轻动一下：填了内容还没保存；操作正在进行；带 `stays` 的弹窗，也就是会丢东西的确认、密钥警告和自己弹出来的询问。没有“保存”按钮的弹窗里，勾选马上生效，所以只看输入的文字。搜索框不算。
- 马上生效的设置用开关，要点“保存”才生效的用勾选框。共用的样式只用 `--p-*` 变量，由两套界面各自的 `tokens.css` 给值。
- 每个视图都有加载、空、错误三种状态。错误显示能看懂的一句话，Git 原文放在“详细信息”里。
- 历史的标题和作者占 3rem，历史线和文字一起放大。分支和标签写在下面，行会因此变高，历史线用直线接上。
- 分支名称在经典界面里从不截断，放不下就换行；玻璃界面里只占一行，放不下时以“…”结尾并滚动显示，全名写在右侧的标题里（两者都是所有者指定）。列表里超过 3 个时显示“+n”，详情里列出全部。其他放不下的文字以“…”结尾，鼠标停上去时循环滚动，关闭动效时改为提示框（`lib/marquee.ts`）。
- Git 标签是黄色加标签图标，两套界面、深浅主题都一样（所有者指定）；分支是中性色。对比度浅色 7.5:1、深色 6.7:1。
- 当前分支是例外：浅蓝底、蓝框、对勾，并写“当前”，排在最前面（所有者指定）。历史、提交详情和分支列表用同一个样式（`Tone` 的 `current`），不只靠颜色区分。
- 看板的各栏紧凑排列：打开或宽度变化时，下一栏补到最靠上的空位（`parts/Packed.tsx`），之后保持所在列和页面里的顺序。五栏并排时没有空位可补，底边改为对齐，放卡片的地方也更大。
- **看板的每一行都从各栏的左边线开始，到右边线结束**：输入框占满剩下的宽度；一行里有几组按钮时，帮助类的靠左，会改内容的靠右（`features/board/BoardTools.tsx`）。“读了几个对话、来自谁”固定在第一行的最右边，卡片、对话和工位沿用同一位置，放不下时另起一行。页边放得下没有底色的按钮多出来的 8px，页面不会左右移动。`even-edges.spec` 会量。
- **一个页面的几个分页，固定放在左右两栏的上方**（`Kit` 的 `Panes` 传 `head`），不放进左栏：左栏放不下时会换行，从只有一栏的“首页”切过去时位置也会跳。GitHub 页就是这样。只显示一边的窄窗口里，它跟着左边走。
- **对齐的规则，两套界面共用**（所有者 2026-12-26 定；样式在 `parts/edges.css`，新页面不用另写）：
  - 上下排列的提示、卡片和输入框从同一条左边线开始，到同一条右边线结束，不跟着文字的长短变。同一张卡片里的几个下拉框一样宽（玻璃界面最窄 13rem）。
  - 没有底色的按钮以文字对齐：它在一行的头或尾时，按钮伸出边线 8px，文字正好在线上。一行里有好几个、可能换行时，外面加 `quiet-buttons`，第二行也对得齐。
  - 切换开关在栏、卡片、表单和窗口里单独占一行时，就占满这一行；在整页宽的地方（例如看板的“列表、平铺……”）和文字一样宽。
  - 几样东西各占一张卡片时，移除它的按钮放在名称的右边（`Kit` 的 `mark`），不和改它的按钮排在一起，也就不会单独掉到第二行：远程仓库、子模块、工作目录、分支规则，和卡片里收回一次分派，都这样。
  - 窄窗口里，弹窗底部和经典界面顶部的按钮换行后占满每一行。
  - 只剩图标的按钮，图标在正中间。文字按宽度藏起来时，它前面的间隔也要去掉（`gap: 0`）。`checks.ts` 的 `check` 会量。
  - `e2e/even.ts` 是量这些的尺子，每次截图都用：差一点没到边、一头齐一头参差、宽窄不一的下拉框、文字没贴边的按钮。末行只剩一个按钮的只记下来，不算失败，因为在哪里换行跟着系统的字体走。不许折行的一排、标题已经滚出窗口的一行都不算。玻璃界面里有三个按钮的弹窗宽 740 像素，三种语言都放得进一行，字体偏宽的系统上也是，由 `consent-buttons.spec` 检查。对话气泡、正文、图表和表格不量。
- **文字要短**（所有者 2026-12-27 定）：按钮写它做的事，说明最多一句，报错写“出了什么事，怎么办”。提醒只留四种：会丢东西、要花钱、会发到电脑外面、要用户同意。少数人才需要的细节（例如用量是怎么算的）用 `Kit` 的 `Disclose` 收起来。上限由 `scripts/check_texts.py` 检查：中文 28 个字，报错 34 个，英文和德文按比例；例外写在脚本里，附上原因。
- **一行自己的排列只用在自己身上**：清单的样式写 `.x > li`，不写 `.x li`，否则行里的文字带着列表时，那个列表也会被排成几栏。`ownRows.test` 会检查。
- 主题、动效、透明度由 `appearance.ts` 写成三个属性，系统设置变化时立即生效。

### 7.2 玻璃界面

规则来自 `clear-glass-ui`，主要参照苹果《人机界面指南》。2026-12-28 起对齐 iOS 27，样子由所有者看小样后定下，见 [方案](plans/2026-12-28-ios-27-look.md)。

- **结构**：左边选，右边看。小于 1024px 只显示一边，左上角返回；小于 650px 视图切换移到底部。设置、添加项目从顶部拉下。
- **“问 AI”打开时占左边，正在看的内容一律留在右边。** 本来只有一栏的页面（GitHub 主页、打开的文件、贡献者）移到右边，不重新加载，正在编辑的文件不丢光标和撤销记录。页面只能用 `glass/Columns.tsx` 的 `Columns` 或 `Whole` 排版，自己写 `<main>` 就会看不到对话。每个页面都由 `ask-everywhere.spec` 检查，新增页面时加进它的清单。
- **边栏折叠和展开时滑动**，标题、视图切换和左右两栏跟着移到新位置（`glass/motion.ts` 的 `fold`）。用浏览器的 View Transitions：页面一开始就是最终状态，移动的只是照片，所以很长的差异也只重排一次。移动时照样能点；再点一次马上反过来。关闭动效时直接切换。小于 1024px 时边栏盖在页面上，由样式自己滑出。
- **玻璃**用于边栏、工具栏、浮条、任务输入框、菜单、弹窗、悬停卡片和提示。普通内容卡片不透明。边缘压暗一圈，左上和右下各一道高光；菜单和面板更厚，背后散得更开。颜色分两层：`--glass`、`--glass-thick` 是滑杆推到最透明时的样子，对比度按它检查；上面再盖一层同色的 `--glass-tint`，只会更清楚。
- **透明度的滑杆**在“设置 → 通用”：从透明到着色，只管这个窗口（`lib/appearance.ts` 的 `owo-tint`，不进 `Settings`，ADR-0059）。玻璃不透明时滑杆不能用，并写明原因。弹窗里放的是卡片，所以盖的是偏灰的 `--sheet-tint`，不透明时是 `--solid-sheet`：最浓和关掉时，一组一组仍然分得开。
- **边缘折射**（`lib/lens.ts`）只画在视图切换、工具栏按钮和菜单上，只有 Chromium 而且有真的显卡才画；别处是普通的模糊。2026-12-28 在 RTX 3070 上滚动 6000 行的改动，每帧中位数 18.5 到 23.9 毫秒，只模糊是 18.2 到 20.3，完全没有玻璃是 16.8 到 17.2（当时电脑很忙）。玻璃的底由 `::before` 画，而 `--lens` 不往里传，所以那里写着 `--lens:inherit`；漏掉时没有模糊，背后的字直接透出来，`glass-tint.spec` 会检查。
- **菜单和面板从按钮的形状展开，收起时缩回去**（`lib/grow.ts`，由 `parts/Lifted.tsx` 和右键菜单使用）。收起时动的是一张照片，点不到，也不读出来。`--p-liquid` 是开关，经典界面没有它，仍然只淡入。关闭动效时直接显示。
- **工具栏和底部浮条下面**均匀地模糊：内容从下面滚过去，不淡出。每一栏各有一条（`.left::before`、`.right::before`），颜色跟着那一栏；没有玻璃时是不透明的。
- **按钮和输入框不描边**，用很淡的灰底；同一件东西的几个按钮并成一组（`.chips`、`.part-do`）。蓝色实底只给主按钮。系统要求提高对比度时，输入框恢复边框。
- **圆角**：输入框 14，卡片和菜单 26，面板和弹窗 32，按钮和标签为胶囊；里面的圆角等于外面减去间距。
- **边栏**贴着窗口的边，只在和内容相接的地方有一道细线。工具栏上浮着的一排高 44px（`--bar-ctl`），别的控件 36px。
- **一段话和它的按钮**（两套界面，所有者 2026-12-27 提出）：字占满整行，按钮在它下面靠左，不和字抢宽度。卡片里“来自这些对话”就是这样（`features/board/CardTalks.tsx`，两套界面共用）。只有一行标题的清单，按钮仍在右边。
- **几个账号的清单**（两套界面，所有者 2026-12-27 提出）：每个账号前面有一个小标记（`AccountMark`：Claude Code、Codex、Antigravity 是我们自己画的形象，其他是两个字母）。“设置 → 用量”里有两个以上账号时，每个账号是一层能展开的文件夹（`AccountGroup`），收起时写着各项还剩多少，快用完的带标签；打开了哪些记在浏览器里。只有一个账号时照旧平铺。API 额度按服务商分，一个服务商有几个密钥或币种时才成为文件夹。
- **切换密钥**：服务商的设置窗口里，密钥排在最上面，没在用的那个有“改用”按钮，点了马上生效。
- **表单按问题分块**（两套界面，所有者 2026-12-27 提出）：一张卡片只回答一个问题。标题已经说清的，不再写一遍名称。没有对话的工位把提示和两个开关收进居中的一块，宽 36rem；用不上的说明（“点工位看细节”）不显示。
- **新任务是一个输入框**（两套界面，所有者 2026-12-28 看小样后定下）：上面是大标题，框里写要做什么，下面一排是权限、检查、模型和开始；框外写在哪里做、每周还剩多少、智能体会自己打开文件。每个按钮打开一个面板（`parts/Dropped.tsx`），Esc、点别处或移出焦点都会关。按 Esc 或点原按钮关闭时，焦点回到按钮。普通输入栏按 Enter 关面板，搜索栏按 Enter 继续留在搜索栏。新安装只列 Claude Code 和 Codex，设好的提供商和已有任务选过的来源也可显示（见 5.144、`features/tasks/ModelPanel.tsx`）。Enter 开始，Shift+Enter 换行。任务开始以后，同一个输入框贴在对话下面，智能体在做时圆按钮是“停止”。它不能盖住要回答的内容（`features/tasks/useQuestionInSight.ts`）：人停在底部时，新的询问自动滚到框的上面；正在往上看就不动；用 Tab 走到的按钮也会让出来，上面的预演播放时变高也一样，直到用户自己滚动。由 `task-question.spec` 检查。只看任务时不启动智能体去问模型。
- **写字的浮条**（提问、提交说明）圆角 26px，左边留 20px：模型名、提示和勾选与输入的字从同一条线开始，不贴着圆角。发送是正圆，和“停止”一样大，字多了也停在最后一行旁边，不跟着拉高（所有者 2026-12-27 提出）。
- 颜色含义见 7.1，选中用中性色，浅黄只给 AI 推断。鲜艳颜色在截图里最多占 3.7%，上限 5%。
- **标签**是矮的胶囊，不能点；能点的按钮更高、字更大。边栏里的状态是普通文字，只有数字加粗，冲突用橙色。
- **标题栏**的项目名、分支、“公开/私有”和归属始终写出来。宽度不到 19rem 时后两项移到第三行的小字，不能只剩图标。视图切换居中，和按钮在同一行，选中的是圆角底色，放不下时在栏内左右拖，淡出的那端还有。它和旁边的按钮是同一种玻璃，细边和投影都要看得见，所以外框不能裁切。`glass/room.ts` 量出两端各要多宽：操作区和标题预留的 10rem 里较大的一个。只有剩余宽度同时小于整排标签的宽度和 18rem 时，视图切换才另占一行；860px 下仍在工具栏同一行（`tabs.spec`）。
- **冲突两侧**不用颜色区分：A 是实心圆，B 是空心圆。
- **差异**的红绿底色压得很淡，同时有 `+`、`-`。
- **来源**：程序算出来的标“=”，用很淡的蓝灰底；AI 写的标“≈”，用浅黄底，像荧光笔划过，并写明要核对。不用星芒图标和紫色。
- `scripts/check_ui.py` 检查对比度的下限、颜色的上限、写死的数值和玻璃的位置。它是规范里脚本的副本。

有意和《人机界面指南》不同的地方：

| 指南 | 这里 | 原因 |
| --- | --- | --- |
| 能撤销的操作不必确认 | 移除项目既确认又能撤销 | 所有者明确要求 |
| 应用不自带外观设置 | 提供浅色、深色、跟随系统 | 所有者的第一个需求 |
| 次要文字对比度较低 | 5.5:1 以上 | 避免看不清的灰字 |
| 使用 SF 字体 | 用系统自带字体 | 许可不允许随产品分发 |

滚动条的通道是 10px，`clear-glass-ui` 写的是主要区域 12px、小区域 8px：所有者要更细的，两套界面也共用一份。

签名有效、检查通过、评审批准和任务已采用等结论用浅底深字，对比度浅色 5.9:1、深色 6.9:1。

### 7.3 经典界面

规则来自 `ui-ux-design` 和 `owo-frontend-ui-release`。

- 颜色、间距、圆角和阴影的数值来自 `ui-ux-design` 的 `brand.css`、`tokens.css`、`owo.css`，变量名也相同。本机装有这个 skill 时，`scripts/check_classic.py` 逐个比对，对不上就失败；规范更新后要么跟着改，要么把例外写进脚本和这里。
- 颜色含义见 7.1，九成是中性色。选中用灰底加粗，悬停用更浅的灰，浅黄加“≈”只给模型写的内容。
- 左边列表是白底，右边灰底上放卡片。卡片 1px 边框、圆角 12，没有阴影；浮层圆角 16，有阴影。
- 标签圆角 6，大多是中性底；与按钮（圆角 8，有边框）区分。侧面不用彩色竖线。
- 冲突两侧固定用蓝色 A 和橙色 B，同时有字母。
- 与规范不同：侧边栏 280px（规范 200 到 224px），因为要显示项目名、分支和状态；字体先用西文字体，否则引号会变成全角宽度；触屏时控件 48px（规范 44px）。
- 侧边栏可收成 60px 的窄条；小于 860px 变成抽屉，小于 760px 单列，小于 650px 视图切换移到底部。
- 抽屉和“问 AI”盖住页面时，焦点移进去，按 Esc 关闭并回到原来的按钮，被盖住的部分不能操作（`classic/cover.ts`）。手机上“问 AI”占满整个宽度；650 到 1180px 时旁边的内容仍然能用，这样可以边问边选文件。
- 文件树的行在鼠标操作时是 28px，比其他列表密，两套界面相同；触屏时是 48px（玻璃界面 44px）。

## 8. 路线图

待办只记在两处，这里不重复：没有单独方案的在 [TODO.md](TODO.md)，有方案的在 [plans/](plans/)。看板读取这些文件，勾选会写回去。

还没有实现的方案：[密钥中心](plans/2026-12-24-key-center.md)、[审计追踪](plans/2026-12-24-audit-trail.md)、[两台设备同步](plans/2026-12-24-sync-between-devices.md)，以及[自己的窗口](plans/2026-12-24-desktop-shell.md)和[更新](plans/2026-12-24-updates-and-autostart.md)里没有打勾的几条。

## 9. 已知限制

- Windows 的程序没有签名，首次打开时系统可能提示来源不明。macOS 没有安装包，原因见第 2 节的平台。
- 1.0.0 是第一个公开的版本，所以自己更新只在测试里走过完整的一遍，还没有从一个发布过的版本更新过。
- 更新时下载整包，约 120 MB。macOS 上只提醒，不自动安装。真实登录后的自动启动没有在三个系统上逐一试过，自动测试只检查写入的内容。
- “问 AI”的工具用本机的 Qwen3.5-9B 实际试过；Claude、OpenAI 和 DeepSeek 只用替身测试过。ChatGPT 用真实的 Pro 账号登录成功过（2026-12-25），提问和从 Codex 查剩余额度还没有用真实的同一个账号核对过。
- MCP 服务器只支持令牌和请求头里的密钥，不支持网页登录。
- MCP 市场：GitHub 没有写明桌面程序可不可以直接查它的目录，可能要停用。目录里前 100 个中约四分之一不能直接添加。检查地址时只看写法，不查一个公开的名字是不是指到局域网。Docker 的标签可以被发布者换掉。还没有从真的目录里添加并运行过一个服务器。
- 外部智能体的名字是它自己报的，没法核实。清单只看得到通过 `owo-git-agent mcp` 做的事。“暂停”挡住的是这些工具，挡不住它在自己的终端里直接读文件或运行 Git。任务里的 Codex 会不会把环境变量传给用户自己接上的 MCP 服务器没有验证过；不传的话，同一个任务也会出现在清单里。
- 申请 Git 操作（5.77）只用替身试过。没有用真的 Claude Code 和 Codex 跑过。时限按文档和 Codex 的源码核对过（5.77 末尾）；Claude Code 超时或被停掉后会不会发“取消”，官方没有写。例如申请超过 2 分钟转到后台，用户在 `/tasks` 里停掉它，弹窗可能还开着，这时点同意仍然会执行。以前接上、又没有写明时限的 Claude Code，如果用户把它的时限调到 10 分钟以下，也会比我们先放弃。`timeout` 能写进去、能读回来，用真的 `claude mcp` 命令在临时的设置文件夹里试过；它是不是真的等那么久没有试。Codex 的确认方式设成 `writes` 时会问两次：先由它自己问，再是我们的弹窗，因为这个工具不是只读的。按名字停掉的智能体改名就能绕过。没有窗口时的系统通知点了打不开申请。
- 拦住外部智能体的 Git（5.126）是提醒，不是保险：脚本里夹带的、用变量或别的写法拼出来的、没有接上钩子的智能体、关掉了全部钩子的都绕得过去。在 Linux 上用真的 Claude Code 2.1.358 和 Codex 0.180.0 加本地假模型试过拦截和等待。Claude Code 已走过“先问我”的完整流程。Codex 完整流程还没试，钩子须在 Codex 里手动确认。macOS 和 Windows 真机还没走过这条流程。Windows 上的 Codex 只照它的源码模拟过：命令当作 PowerShell 来读，所以更常说“不确定”，每条命令要多等 PowerShell 启动。Codex 改到沙箱外重跑同一条命令时会再问一次。
- 智能体任务只在 Linux 上实际运行过。Codex 用真实账号试过手动模式；Claude Code 用真程序加本地假模型试过四种模式，它的自动审查、额度和真实账号都没有验证。互看、互问和读代码前询问已用真实的 Claude Code 或 Codex 在 Linux 上走过。到保留额度停下也在 Linux 上试过 Claude Code，Codex 还没试。还没用真的在线 API 或本地模型派任务。
- 历史里的密钥只查本机有的内容：远程上已经删除的分支、没有获取的提交、别人的 fork、GitHub 的拉取请求和 wiki 都查不到。没有窗口时的系统通知只在 Linux 上试过，Windows 和 macOS 的没有实际运行过。
- 自己的操作在演练和执行之间，如果只是一个本来就改过的文件又变了，不会重新演练。文件太多的项目不演练，只有普通的确认框。
- 预演管不到写出完整路径的 Git（`/usr/bin/git`），也管不到用户在终端里自己开的智能体。Windows 上的替身只做了编译检查。
- 排队只管加了前缀的命令和任务后的检查。智能体的命令有自己的时间限制（Claude Code 默认两分钟，到时转到后台继续），等待也算在里面。队伍没有在 Windows 和 macOS 上实际运行过，只做了编译检查。
- 任务只保护所在的仓库。权限放得越宽，智能体能碰到的其他东西越多；陌生的仓库用“计划”或“手动”。
- 费用只是估算：价格写在程序里，服务商改价后要更新程序或自己填写；不知道中国节假日，所以 DeepSeek 在节假日会算贵；中途停止的请求通常没有用量。安装这个版本之前的请求没有记录。
- 在别处进行的对话（5.118）：只数得到记录还在的，Claude Code 平时只保留 30 天。在终端里接着 Codex 任务的对话说的，要等任务再运行一轮，才算进任务的用量。这台电脑认不出页面传来的时区名时，日期按现在的时差分，夏令时的另一半年里会差一小时，账本也一样。收到的 token 用记录里写的数；官方文档说 SDK 消息里的这个数只是占位，记录里是不是也这样，还没有核对。Codex 的 `source` 和 `originator` 按公开的源码区分桌面版、编辑器和终端，没有用真实的记录核对；分不清的写“记录里没写”。自己填的价格不用在这里。
- 一个项目的 token 总数（5.127）：只有打开那张卡片或“用量”时才读记录，30 天都没有打开过，中间被 Claude Code 删掉的就数不到。估算按有提交的天数算，只能看量级：没有用智能体的提交、用了却没有提交的日子都会让它偏。
- 单个文件的差异最多显示 6000 行，没有行内差异。
- 差异只含改动附近的几行，从多行注释或多行文字中间开始时，前几行的颜色可能不对。没写语言、也没有明显特征的代码块按原样显示。
- 子模块里没推送的提交，按本机记得的远程分支判断。只被本机标签指到的提交也会检查。要用户自己去推送。里面还有子模块时，那一层要先把外层加进列表，再从那里管理。早年的 Git 把子模块的历史直接放在它自己的文件夹里，这种打开以后和别的项目并排，不显示“属于”哪个项目。
- 整理提交时不能拆分一个提交，也不能改动已经推送的提交。
- 工作目录（worktree）不能在程序里移动，也不能给忽略的文件（例如 `.env`）自动做副本。
- 就地编辑没有补全，适合改几行，不代替编辑器。
- 自己的窗口在 Windows 11 上实际打开用过（2026-12-25），只试了安装、签名密钥和任务栏；在 macOS 上只由 CI 打包和安装，还没有人打开过。两个系统上都没有签名。没有签名时，macOS 不显示系统通知。
- 自己的窗口要跟着 Electron 升级：每个大版本大约维护半年。
- 贡献者按行数统计，生成的文件和依赖清单也算在内，和 GitHub 一样。
- Office 文件只对比内容，不还原版面；图表只显示数值，Excel 里图表和图片的变化只提示、不显示。
- Git LFS 保存的文件不能预览，只提示它在 LFS 里。
- 压缩包不支持 rar、分卷和压缩包里的压缩包；有些旧程序写的文件名会显示成乱码，常用中文除外。
- 不支持 Excalidraw、HTML（Wiki 的页面除外）、OpenDocument 和旧版 Office 格式（`.doc`、`.ppt`、`.xls`）的预览。视频和音频能否播放取决于浏览器的解码器：MKV 里的 H.264 可以，H.265 多半不行；AVI、WMV、MPEG、WMA、AIFF 和 MIDI 完全不行，只能交给系统播放器。
- SSH 密钥有口令时要先 `ssh-add`；程序不会弹出口令输入框。
- 路径不是 UTF-8 的文件无法操作。
- 待办文件分两步改名（先复制，看板读过一次，再删掉旧的），或者被 Git 忽略的待办文件改了名，看板把里面的每一行当成新的：手动加的标签、重要程度和指定的对话不会跟过去（5.107）。
- 一个对话中间的那个文件不见了、两头又没有相同的回答时，认不出是同一个，会有两张卡片（5.93、5.122）。
- 看板只读取本机的 Claude Code 和 Codex 对话，读不到网页版和云端的。按固定的词识别没做完的事，换了说法会漏掉。项目改名或移动后，旧文件夹的对话不会跟过来。
- 只管理 GPG 密钥。SSH 和 X.509 签名能识别和显示，但不能在这里设置。
- GitHub 的功能只支持 github.com，不支持 GitHub Enterprise 和 SSH 主机别名。
- PR 只能从同一个仓库的分支发起，不支持从 fork 向上游提交；没有逐行评审和改动文件的列表。
- 工作流需要输入项时要到网页上启动。评论只显示最近 50 条。
- 代码编辑器没有补全、跳转和错误检查。没保存的内容在关闭窗口后丢失。文件树不能新建、改名和删除文件。
- Wiki 改名不会更新其他页面里的链接。
- 依赖包只读名单（npm、pnpm、Yarn、Cargo、Go、Dart），不能查新版本、漏洞，也看不出是谁带进来的。只有 npm 的锁文件写许可，其他的都是“未知”。Go 1.16 和更早的 `go.mod` 不写全。不读 `pubspec_overrides.yaml`。Yarn 的 `catalog:` 只显示用着的版本，不显示要求。子模块里的包要在子模块自己的项目里看。锁文件列出所有系统要用的包，Cargo 没有写哪些在这台电脑上用不到，也会列出没有启用的可选功能要用的包。
- Mermaid 图里的字不能直接选中，要从源码里复制；图上的 HTML 标签按原样显示，图标库里的图标不显示，图里写的主题不用。单独的 `.mmd` 文件、AI 的回答、Issue、PR 和发布说明里只显示源码。C4 图里自己指定浅底色时，字仍是白的，要同时指定字色。公式的画法在 Firefox 和 Safari 上没有试过。
- 插件带来的 skills 不显示；已安装的 skill 可以关闭，不能在这里删除，本程序自带的除外。

## 10. 变更影响

| 改动 | 必须连带检查 |
| --- | --- |
| 接口或请求字段 | `docs/api/openapi.json`、`web/src/api/` 里对应的类型文件、`API.md` |
| 错误码 | `codes/`、三份译文 |
| 保存的数据 | 版本号和转换、`openapi.json`、`web/src/api/` 里对应的类型文件 |
| `logic/` 返回的内容 | 两套界面 |
| 从对话记录算出来的内容（`domain/work`、`talks/`） | `scripts/measure_memory.py`，和旧版本比一次 `--compare` |
| 某一套界面增加操作 | 另一套也要有；测试对两套都跑 |
| 版本号 | `Cargo.toml` 为准，`check_versions.py` 列出其余位置 |
