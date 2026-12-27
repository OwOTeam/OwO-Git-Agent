# 变更记录

## [Unreleased]

### 修复

- 刚回复的对话会显示正在工作。钩子先报收尾时，没做完的清单会显示还差几步。
- Codex 子代理会出现在派出它的对话下。子代理的问题交给上级，看板、工位和提醒会按这个关系显示。

### 新增

- **智能体可以自己查各家订阅还剩多少了。** 外部智能体、从本程序派出的任务和“问 AI”都能调用只读的 `quotas` 工具，看到每个已安装智能体的剩余百分比、重置时间（带时区）、按当前速度撑不撑得到，以及你留给自己的那条线。不含账号、邮箱、金额和读数历史；读不到、没登录、不是订阅会写明原因，不写成 0。
  - 在“设置 → AI 服务”里点开 Claude Code 或 Codex 的设置窗口，可以分别为 5 小时额度（默认 10%）和每周额度（默认 5%）设定“给自己留多少”（0 到 90，0 表示不留）。它和提醒线分开，是给智能体看的约定，不是锁。
  - 通用技能包新增了额度的配合规则：带队的派活前和每做完一块看一次，快到线时停在完整的一步。

### English summary

- Agents and “Ask AI” can now call the read-only `quotas` tool to see what is left of each installed agent's subscription, when it resets (with timezone), whether it lasts at the current speed, and the share you keep back for yourself. It leaves out accounts, emails, money and reading history, and states plainly when limits cannot be read, are signed out, or come from an API key instead of writing 0.
- Under Settings → AI services, each agent window lets you set how much to keep for yourself on the 5-hour limit (default 10%) and the weekly limit (default 5%), from 0 to 90. This is an agreement read by agents, not a lock, and stays separate from the warning threshold.
- The built-in skill pack adds quota rules: the lead checks `quotas` before handing out work and after each piece, and stops at a complete step near the reserve.

### 新增

- **技能页认得 Antigravity 了。** 只装了 Antigravity 的电脑不再被误认成 Gemini CLI；两者同时安装时会分开列出。
  - 关掉技能会写进它自己的 `~/.gemini/config/skills.json`（只改 `exclude`，其他内容一字不动）。按项目关时写进项目的 `.agents/skills.json`，界面会提醒它进入 Git 并影响其他人。
  - 自带的通用技能包要装给所有项目，Antigravity 才看得到（它会忽略项目里指向外面的链接）。按项目安装时不再把它列进去，技能页里也不把项目里指向外面的链接算成它的。
- **“设置 → MCP”里现在能管本程序自己的服务，并能一键接上 Antigravity。**
  - 最上面新增“本程序自己的服务”：一键接上或断开 Claude Code、Codex 和 Antigravity，折叠清单里列出 12 个工具（11 个只读，1 个要你同意），下面还有可以复制的命令 `owo-git-agent mcp`，方便其他支持 MCP 的程序接入。原有连向外部服务的内容移到下面的标题下，原有入口都保留。
  - 接上 Antigravity 时只改 `~/.gemini/config/mcp_config.json` 里的 `owo-git-agent` 一条（时限 30 分钟），不启动 `agy`，其他内容一字不动；读不懂就不写，断开后恢复原样。Antigravity 默认每次用工具都问你，可在它的设置里放行 `mcp(owo-git-agent/*)`；申请 Git 操作仍要在本程序里同意。
- 新建 GitHub 仓库后首次推送、推送标签、下载 Wiki 和更新子模块时也能看到进度。一次更新多个子模块时，会显示正在处理第几个。
- **一个项目从头到尾用了多少 token**，在看板 → 对话的最上面：
  - 终端和桌面版里的对话、从这里派出的任务和“问 AI”加在一起，同一条回答只算一次。
  - 总数分成新读取、写入缓存、输出和从缓存重读。从缓存重读的往往最多，也最便宜。
  - 能按月、模型、智能体看，也能点开用得最多的十个对话。
  - 查得到的写“至少”。更早、已经没有记录的部分，按你有提交的天数另外估算，太少就写“未知”。
  - 数过的会留下，Claude Code 以后删掉记录也不变小。只留数字，没有对话内容；关掉读取许可时照旧删掉。
  - 走 API 约多少钱单独一行，用订阅不会这样收费。
- **外部的智能体用 Git 之前先问你。** 你自己终端里的 Claude Code 或 Codex 要提交、合并、推送时先停下来，你在这里看过完整的命令和预演，同意了它才接着运行；不同意可以写一句理由，它看得到。
  - 默认关。在“设置 → AI 服务”里接上智能体、选项目；看板的“工位”里也能开关。写进智能体的设置之前，先列出改哪个文件、加什么。
  - 最多等 10 分钟，没回答算不同意。只是查看的命令不用等。
  - 本程序没开着时命令照常运行，下次打开时列出漏看了哪几条。
  - 这是提醒，不是保险：脚本里夹带的 Git、换一种写法的命令会绕过去。

### English summary

- The Skills page now recognizes Antigravity apart from Gemini CLI: only installed agents are shown, toggling writes `~/.gemini/config/skills.json` (only `exclude`, leaving everything else untouched), and project toggles write `.agents/skills.json` with a note that it goes into Git and affects others. Antigravity ignores project symlinks pointing outside the project, so the built-in skill pack must be installed for all projects for Antigravity to see it; project installs no longer list it and say why, and the Skills page skips outside symlinks for it.
- Settings → MCP now manages this program's own MCP server at the top and can connect Antigravity in one click (editing only `mcpServers.owo-git-agent` in `~/.gemini/config/mcp_config.json` with a 30-minute timeout, never launching `agy`, leaving everything else byte-for-byte intact and refusing unreadable files). A folded list shows all 12 tools (11 read-only, 1 needing your consent), and `owo-git-agent mcp` can be copied for other MCP-capable programs. External servers stay below under their own heading.
- Agents in your own terminal can ask you before they change something with Git. Claude Code or Codex stops, you see the whole command and its preview here, and it goes on only after your yes. A “no” can carry a sentence for the agent. It is off until you connect an agent and choose projects under Settings → AI services.
- It waits for up to 10 minutes, and no answer counts as “no”. While this program is closed, commands run as before, and the next time you open it you see which ones. This is a reminder, not a lock: Git inside scripts gets past it.

### 新增

- **给本程序加星以后有一个小惊喜。** 星星从按钮上跳起来，被标志里的猫头鹰接住，它会告诉你是第几颗（查不到就不写）。随时能接着点别的，按 Esc 跳过；关掉动效时直接显示最后的画面。只放一次。
- 之后立体办公室的墙上挂着你的星星，门上坐着戴星星帽的猫头鹰。不想看到它们，在“设置 → 关于”里收起来。
- 没登录 GitHub、在网页上加了星的，回来点“已经加过了”也一样。

### English summary

- See how many tokens a project has used since it began, on top of Board → Conversations: conversations in a terminal or the desktop app, tasks started here and “Ask AI” together, and every answer once. The total stands with its four kinds, because most of it is usually read from the cache again, which is cheap. Look at it by month, model or agent, or open the ten conversations that used most. What was found is “at least”; the time before the first record is an estimate of its own, or unknown. What was counted stays, also after Claude Code has deleted a record. What it would have cost through the API stands apart, because a subscription is not charged like that.
- After your first star for this program there is a small surprise: the owl of the logo catches it and tells you which star it is, if GitHub knows. It is never in your way, and Escape skips it.
- From then on your star hangs in the 3D office, and an owl with a star on its cap sits above the door. Settings → About puts them away.

### 改进

- **随程序发布的通用技能包跟上 1.0.0。** 补上了拦住 Git 的钩子、密钥检查、子代理问题交给上级、工位与对话列表的状态规则、`request_git` 的时限与一次性模式（`codex exec`、`agy -p`）、Antigravity 沙盒、子模块与工作目录，以及排队退出码和复用条件；修正了 `references/board.md` 里清单步骤上限的说法。
- **看得出一个对话做没做完。** 看板 → 对话里，以前没在工作的都写“开着，没在工作”。现在写最后一轮做得怎样：
  - “做完了”“等你回答”“停下了，还差 3 步”“被停下了”“失败了”。问题和失败的原因直接写在下面。
  - 这是从对话的记录里看出来的，标题不写 `[WIP]`、`[done]` 也认得出；写了的，会一起算进去。记录里看不出来的写“看不出做没做完”，不猜。
  - 橙色只表示现在轮到你了。关掉的、一天没有动静的，字还在，不再是橙色。
  - 指上去，或用键盘走到那一行，看得到为什么；打开对话也写着。
- **工位和对话清单说的一样。** 标题写着 `[WIP]` 这类标记、又停下来的，工位上现在写“停下了，等你接着说”，以前写“做完了”。
- 对话详情的“它派出的”里，标签和旁边的字对齐了。
- **点了以后不再一下子跳。** 两套界面都一样：
  - 展开和收起是推开的，下面的内容跟着移，按钮不会突然换位置。例如新建任务里勾上“做完后运行检查”，“开始”按钮慢慢往下让。
  - 暂存一个文件、置顶一个项目、卡片换一栏时，它从原来的地方滑过去，其余的让出位置。
  - 换标签页、加载完成时，新的内容淡入；菜单从按钮那边出来。
  - 打字、方向键、快捷键、拖动和自己刷新的内容照旧马上到位，不会拖慢你。动画没放完也能接着点。
  - 不想要的话，在“设置 → 通用”里关掉动效，内容一样，只是马上到位。
- **一个对话处处都算一个。** Claude Code 有时换个文件接着说，以前看板上会多出一张卡片，看起来像没用的副本。现在：
  - 只有一张卡片，标题跟着最新的走。你在旧卡片上加的标签、说明、位置和指定的对话都合到这一张上。
  - 打开对话能从第一句读到最后一句，换文件的地方有一行小字。查找能找到每个文件里的话。
  - 永久删除时，清单里写明有几个文件、各多大。要么一起删，要么都不删。
- **旧对话只有在新的一份里什么回答都读得到时，才会收进垃圾桶**，能从那里打开新的那份。有一条回答只在旧的里面，就留在看板，写着“从这里分出去”。
- **永久删除之前写明会少什么**：别的对话是从这个分出去的、开头只在这里有时，先列出是哪个。新的那份删掉以后，旧副本留在垃圾桶，写明是剩下的一份。
- **任何对话都能移到垃圾桶。** 在“对话”的列表或卡片的菜单里点“移到垃圾桶”，文件不动，随时能放回来，标签、位置和内容都和原来一样。还开着的、一小时内有动静的不能移，会说明原因；移过去以后又接着用的，自己回到看板。
- **垃圾桶分成“你删掉的”和“程序收走的”**，各有自己的“全选”。只有“永久删除”、看过清单并确认以后才真的删。
- **归档的对话单独放。** 在 Claude 桌面版里归档的，和你在这里归档的，都收在“对话”最下面，平时只显示个数，能打开、能找、能取消归档，不会进垃圾桶。桌面版的归档只读取，不改动；在这里做的只记在本程序里。
- 垃圾桶里有新的作废对话时，看板上面有一行字说明有几个、占多大，点“看看”或“先留着”就不再提。程序不会自己删除。
- **占用的内存少了很多。** 开着“工位”页时，以前几分钟后会到 1 GB 以上，看过的项目越多占得越多。现在同一份内容只放一次，三天没打开的项目不再占内存。显示的内容不变；很久没打开的大项目，第一次打开会慢几秒到二十几秒。

### English summary

- Updated the built-in skill pack to match 1.0.0: the Git hold hook, secret checks, subagent questions going to the parent conversation, desk/list outcome rules, `request_git` timeouts and one-shot modes (`codex exec`, `agy -p`), Antigravity's sandbox, submodules/work trees, queue exit codes and reuse rules, and fixed the step-limit description for to-do lists.
- Board → Conversations now says how the last turn of each conversation came out: done, waits for your answer, stopped with steps left, stopped by you, or failed. It used to say “Open, not working” for all of them. No mark in the title is needed, and what the record does not say is called “not clear”, never guessed. Orange means it is your turn now; what is closed or was quiet for a day is no longer orange. The desks say the same, so a conversation with `[WIP]` in its title that has come to rest counts as stopped there, not as done.
- After a click, things no longer jump: parts are pushed open and shut, rows slide to their new places, and new pages fade in. Typing, arrow keys, shortcuts and what refreshes by itself are as quick as before. With motion switched off, everything is in its place at once, and pages, windows and menus no longer blink when they open.
- A conversation that Claude Code went on with in another file is one card now, reads from the first word to the last, and is deleted as a whole or not at all. What you did to its older cards is kept.
- An old conversation only goes to the trash if every answer in it can be read in a newer one. Otherwise it stays and leads to the one that branched off. Before you delete one for good, you see which other conversation would lose its beginning. A line above the board tells you once when something new is in the trash.
- You can move any conversation to the trash and put it back with its card just as it was. The trash keeps those apart from what the program sorted out. Only “Delete for good” deletes files.
- Archived conversations have a place of their own below the list, also those archived in the Claude desktop app. That archive is only read.
- The program needs far less memory. With the desks open, it used to grow to more than 1 GB within minutes, and to keep something of every project you had looked at. What it shows is the same. A large project that you have not opened for three days takes a few seconds longer the first time.

### 改进

- **OpenAI 和 ChatGPT 分得清了。** “设置 → AI 服务”里选谁来回答时，按怎么付钱分成订阅账号、API 密钥和自己的设备，选中的下面写明从哪里扣。OpenAI 改叫“OpenAI API”。
- “设置 → 用量”的三组改成看得懂的名字：**本程序**、**派出的任务**、**外面的对话**，下面各有一句话写明算的是什么。以前叫 API、智能体、外面的对话。
- 工位“要你处理”里的“已经回答了”改成“标为已回答”，旁边写明点了会怎样。
- 对话的关系图一打开就看得到正在工作的那个，几个都在工作时是带队的那个。以前对话多了，它在很下面，要自己找。打开以后不会再自己移动。
- 从菜单打开却打不开时，说明原因的消息跟随系统语言：中文、英文或德文，其他语言显示英文。命令行里照旧用英文。
- Windows 上，没有打开过窗口、也没有选过语言时，系统通知也跟随系统语言。例如推送过的密钥需要更换，或者一个智能体在等你同意。以前是英文。

### 修复

- **在终端里接着任务的对话说过以后，任务的用量不再多算。** 以前之后的每一轮都会把终端里用掉的再加一遍。现在每一轮只算自己的，终端里用掉的算在“外面的对话”。只影响 Claude Code。
- **用量的日期在夏令时的另一半年不再差一天。** 例如冬天查看时，7 月 1 日 0:30 用掉的以前算到 6 月 30 日。“用量”的日历、某一天和项目的总数都改了。
- **看板上的对话不再给出猜的金额。** Codex 的记录多半不写用了哪种速度，每种速度价格不同；以前看板按普通速度估算，“外面的对话”却写“未知”。现在两处都写“未知”并说明原因，明写普通速度的才有金额。Claude Code 用加速档的回答也一样。

### English summary

- After you went on with a task of Claude Code in a terminal, every later round of the task counted that part again. Now each round counts only its own, and what you used in the terminal is under “Elsewhere”.
- Usage has the right day in the other half of the year, too. Seen in winter, something from half past midnight on July 1 was counted for June 30.
- A conversation of Codex on the board has an amount only if its speed is known, as under “Elsewhere”. Before, the board guessed the usual speed.

### 修复

- **待办文件改了名，卡片还是原来那些。** 把 `TODO.md` 移到 `docs/TODO.md`，或者给计划换个文件夹，你加的标签、重要程度、指定的对话、改过的标题和排好的位置都跟过去。选过“读这个文件”的，改名后照样读。旧文件还在时不会猜，要等它不在了、新文件里有同样的内容才算改名。
- 用键盘按下“获取”“提交”这类按钮，做完以后焦点还在原处，不用从页面开头重新按 Tab。忙的时候再按、或者再按 Enter，也不会重复提交。
- 开关、勾选框和单选也一样：用键盘按一下空格，保存完焦点还在上面，能接着按 Tab；保存时再按不会存两次。例如“开机后自动启动”、每个 skill 的开关和看板的“计划文件”。
- 按住 Enter 或空格不放只算按一次，不会顺带同意刚弹出来的询问。
- 几个询问接连出现时（AI 要用工具、把代码交给云端），焦点不再留在上一个的“同意”上。
- 关掉动效以后，换页、打开弹窗和菜单不再先空白一下。
- 开关一个 skill 时，只改智能体设置文件里的那一处，不再把整个文件重新排版，Windows 的换行也照旧。关掉再打开，文件和原来一字不差；只有原来就空着的一组，或者原来没有这个文件时，样子可能不同，内容一样。让 Codex 多等一会儿的设置也这样写。

### English summary

- The board keeps its cards when a list of tasks gets another name, for example when `TODO.md` moves to `docs/TODO.md`: labels, importance, the chosen conversation, titles and places all stay.
- A switch or a box keeps the keyboard focus while it is saved, and a second press does not save twice.
- The map of conversations opens with the one that is at work, or else with the one that leads. After that it does not move by itself.
- On Windows, messages of the system are in the language of the system, too, if you have never opened a window or chosen a language.

### 新增

- 第一次打开时，引导会自己播放：点一下“看一遍”，约 75 秒看完能做什么，不用先有项目。能暂停、跳过，也能一步步看；看完可以再挑看板、工位、AI 帮手和交给智能体。
- “设置 → 通用”里可以接着看、从头看，或只看其中一段。已经在用的人会收到一次提示。

### 变化

- 认位置的导览改成可选，在引导的最后一页和设置里。看完会回到原来的视图。

### 修复

- 在引导里添加完项目，不再显示同一个“添加”按钮。
- 在引导里换界面后，焦点落在主按钮上，按回车不会再关掉引导。

### English summary

- The introduction now plays by itself: about 75 seconds that show what you can do, without a project of your own. Pause it, skip it, or go step by step, and then choose more parts to watch.
- Settings → General lets you go on where you stopped, start again, or watch a single part. The tour of the window is optional.
- Fixed: projects that were just added in the introduction are no longer offered again, and Enter no longer closes it after a change of the interface.

### 新增

- **MCP 市场**：在“设置 → MCP → 市场”里搜索 GitHub 的 MCP 目录，给“问 AI”找工具，不用自己上网抄命令。第一次先征得你同意；添加前看到完整的命令和它要什么；添加后先不运行，点“运行一次”才启动，下载时随时能停；版本固定，点了才检查更新。支持 npm、PyPI、Docker 和 https 网址。
- MCP 服务器除了 `Bearer` 令牌，也能用别的请求头，例如 `X-API-Key`。目前只有来自市场的可以。
- 要在网页里登录的 MCP 服务器会说明原因，不再只写“连不上”。

### 变化

- MCP 服务器有了自己的一页：“设置 → MCP”。原来的清单、开关、密钥和许可都不变；“AI 服务”里留了一行，点“打开”就到。

### 新增

- **在别处进行的对话也算进用量。** “设置 → 用量”多了一组“外面的对话”：在终端、Claude 桌面版或编辑器里用 Claude Code、Codex 进行的对话，按天、模型、项目和程序列出用了多少 token。
  - 同一条回答只算一次，接着说或分出去的对话不会重复；从这里派出的任务仍在“智能体”里。
  - 金额只写“走 API 大约多少”，用来比较，不算进费用、额度和提醒。Codex 的记录通常不写速度，所以它多半没有金额。
  - 有读不出来的记录时会写明，不会当作没有。
  - 要先允许读取对话。只保存数字、时间、模型和文件夹，不保存说过的话；关掉许可，数过的也会删掉。

### 新增

- 工位有了立体版：一间能转动的办公室，每个带队的对话一个办公区，成员围着坐。新的对话或子代理从门口走进来坐下，派活、汇报和合并看得见东西递过去，拖动时间能看大家今天怎么陆续来的。窗口太窄、没有显卡加速、动效关着或太慢时自动换成平面版，并写明原因；右上角随时能换。

### 新增

- 侧边栏里看得出哪个项目正在被智能体开发：图标下面两盏小灯轮流亮，指上去写明是谁、在做什么、多久了，点一下就到那个项目的工位。等你决定时是橙色问号，额度用完时是灰色时钟。侧边栏收起后只留一盏慢慢呼吸的灯，折叠的分组写明有几个项目在做。“设置 → 通用”里的“小灯闪动”能单独关掉，关掉后灯一直亮着，旁边写“在做”。

### 修复

- **看得到 Codex 做了什么。** 新版 Codex 把要做的事写成一小段脚本，以前“对话”和“工位”里只看得到“exec”。现在它运行的命令、改的文件和用的 MCP 工具都照样列出来，撞车提醒、用时和提交也跟着对了，每件事只算一次。
- **Codex 在后台的命令也列出来**，和 Claude Code 的一样有类别、用时和结果。0.176 起在跑时就看得到，0.162 到 0.175 要等它结束。更早的版本没有全部记下来，那里会写明可能不全。
- Codex 说完了话、命令还在后台跑时，对话写“正在工作”，不再写“做完了”。没写下什么时候结束的，一小时没有动静就不再这样算。
- 重新看一个 Codex 的对话时，用过的工具写真正的名字，不再都是“exec”。

### English summary

- Fixed: what Codex does is visible again. Its newer versions put their work into short scripts, and conversations and desks only said “exec”. Commands, changed files and MCP tools are listed as before, each of them once.
- Commands that Codex leaves running in the background are listed like those of Claude Code: while they run from Codex 0.176 on, and once they are over from 0.162 on. Older versions did not write all of them down, and the page says so.
- A conversation of Codex counts as working while such a command runs, even if Codex has said its last words. Without news for an hour, it no longer does.

## [1.0.0] - 2026-12-27

代号 **Big Bang**，第一个公开版本。OwO! Git Agent 是在自己电脑上运行的 Git 客户端：一处管理所有项目，动手之前先看结果，也可以让 AI、Claude Code 和 Codex 帮忙。[安装方法](https://github.com/OwOTeam/OwO-Git-Agent#下载安装)。

*An English summary is at the end.*

### 项目和文件

- 侧边栏管理所有项目：分组、置顶、筛选、图标，`Ctrl+K` 快速切换。可以选择或扫描文件夹、拖进窗口，或导入 Sublime Merge 的列表；已经在列表里的会提醒，并能直接打开。移除前先确认，还能撤销，不会删硬盘上的文件。
- 每个项目都写明有什么等着处理，以及仓库是公开还是私有、是不是自己的。
- 接管还没有 Git 的文件夹：先说明会发生什么，同意后才执行 `git init`，原有文件不动。接着建议忽略哪些内容，检查密钥后由你提交。
- 文件树标出改动，点开就能看，也能带语法高亮地修改；可以显示被忽略的文件。
- 在项目文件夹里打开终端。
- 占用空间：看一个项目占多少磁盘、是什么占的、哪些能重新生成。
- 依赖包：看项目用了哪些别人的包，直接用的和被带进来的分开，写明版本、许可和会不会在安装时运行自己的脚本。支持 npm、pnpm、Yarn、Cargo、Go 和 Dart / Flutter。只读文件，不联网，也不运行包管理器。

### 日常的 Git

- 查看、暂存（可按段）、提交、修改上一次提交、放弃改动；双击差异里的一行就能直接改。改动可以平铺，也可以按文件夹看，文件夹能整个暂存。
- 历史图、搜索、文件历史、逐行作者、贡献者统计，并写明一共有多少个提交和多少人；当前分支始终标在最前面。
- 分支、标签、收起改动、获取、拉取、推送，以及摘取、撤销、移回、整理未推送的提交、比较和操作记录。
- 获取、拉取和推送时，右上角写明进行到哪一步、传了多少、多快、大约还要多久，随时能停，也能缩小。中途断线会先问服务器收到没有，再告诉你结果。
- 标签列表写明每个标签是不是和服务器一致，由你勾选要推送和要取回的。
- 管理远程仓库和远程分支。
- 工作目录（worktree）：同一个仓库同时打开几个分支，各在一个文件夹。可以新建、切换、锁定和删除，删除之前列出会丢掉什么。
- 子模块：该停在哪个提交、现在停在哪、多了或少了哪些提交。可以下载、更新、添加、移除和改地址，也能像普通项目一样打开。联网之前写明会联系哪里。
- 签名：选择或创建 GPG 密钥，提交和标签显示是否有效，标签没有签名时先提醒。在这里登录 GitHub，也能退出。
- 忽略规则：一处查看和修改所有规则，保存前说明会影响哪些文件，能看出一个文件为什么被忽略。

### 动手之前先看结果

- 会改动仓库的操作先在副本里试一遍，画出前后的样子，写明会变的文件、冲突和会丢的提交，你同意才执行。你决定时项目变了，就重新试一遍再问。
- 合并前同时预演 merge 和 rebase，给出推荐和理由。
- 冲突界面说明两边各是什么，不用 ours / theirs，可以逐处选择或编辑，随时中止。
- 有风险的操作之前自动备份，可以恢复；强制推送和清理远程分支之前也会。
- Git 切换、合并时会默默换掉被忽略的同名文件，例如手写的 `.env`。这里会先停下，写明是哪几个。

### 密钥检查

- 提交和推送之前，在本机查一遍密钥和密码，写明在哪个文件的第几行。可选的 Git 钩子让终端里的提交也先检查。
- 在后台查全部历史。已经推送出去的会提醒，直到标为已更换，并说明去哪里换。
- 只在这台电脑上查。发给 AI 的内容用同一套规则遮盖。

### 预览和对比

- Markdown、代码、图片、SVG、PDF、声音和影片；图片和 PDF 可以前后对比，点开能占满窗口、缩放和拖动。
- Markdown、GitHub 首页和 Wiki 里直接显示 Mermaid 图和公式，不联网也能用。
- 文档里的网络图片默认不加载，可以在设置里打开；只放在内存里，不写硬盘。
- Word、PowerPoint 和 Excel：改了哪个词、哪一页、哪个单元格。
- 压缩包（zip、7z、tar 等）：列出并对比里面的文件，有密码时询问，不保存。
- draw.io 图：在图上标出新增、删除和修改。
- 太大或不支持的文件写明原因、大小和 MD5。

### GitHub 和 Wiki

- 仓库首页、star 和 fork、CI 和日志、拉取请求、Issue、发布版本和附件；可以新建仓库，推送与否由你选。
- 分支保护：看一个分支有哪些要求、来自哪里、管不管你，也能新建、修改和停用规则。保存前并排列出“现在”和“改后”，会把自己挡在外面的先提醒，改过的能恢复。
- 推送、合并和变基之前，先说会不会被 GitHub 的规则挡住，是哪一条。拉取请求被挡住时写出还缺什么。
- 把项目里的文件夹或 GitHub 的 wiki 当作 wiki 来读和写，边写边看。

### 看板

- 读取本机 Claude Code 和 Codex 的对话，以及项目里的 `TODO.md`、`PLAN.md` 等文件，列出想法、计划、进行中、待验收和完成的事，不用再看的收进归档。第一次读取对话前会问你。
- 拖动整理，勾选能写回文件；标题写成 `[状态-类型] 标题` 就能自动归类。感叹号表示重要程度，例如 `[!!api]`。新任务可以写进项目的待办文件，写之前先看到写在哪一行。换分支、改标记或挪动那一行以后，你加在卡片上的标签、重要程度和标题还在；分不清是哪一行时不写文件，并说明原因。
- 标签、排序、分组和查找。可以让 AI 重新起标题或建议先后顺序，发送前写明发给谁、大约多少钱，新旧对照后由你勾选。
- “对话”：每个对话在做什么、做完几步、改了哪些文件、后台在跑什么、用了多少 token，两个对话改到同一个文件时会提醒。可以平铺，也能看时间线和三种关系图。
- “工位”：带队的对话和它派出的围坐在一起，写明每个在做什么，要你处理的单独列在最上面。能回放今天任何一刻。很长的对话换了一份记录接着做，也还是同一个工位。最上面一行写明额度照现在的速度撑不撑得到重置。
- 从卡片里阅读对话，或回到 Claude 桌面应用里继续。没有得到回答的对话进垃圾桶，可以放回。

### AI

- 写提交说明、解释冲突和集成方式、改选中的几行、回答项目里的问题。支持 Claude、OpenAI、DeepSeek 等云端模型，以及 Ollama 等本地模型；也可以接自己的网关，并给它起名字。不设置就不会用到 AI。
- “问 AI”会自己查文件、历史、占用空间和 CI，并写明查过哪里。它只能提议 Git 操作，先预演，你同意才执行。可以接上你自己的 MCP 服务器。
- 用量日历和费用估算、余额查询和提醒，本地模型单独一组。套餐内的和按量付费的分开算，分不清的写“未知”，不当作免费。一个提供商可以存多个密钥，密钥放在系统的密钥环里。

### Claude Code 和 Codex

- 把任务交给它们：选模型、思考档位和四种权限，看得到过程，验收时采用、退回或整个撤回。默认不允许推送。它们自己打开文件，`.env` 也读得到，所以每个项目单独询问一次，和“问 AI”的许可分开。
- 它们的 Git 命令先预演并备份，再等你同意。会丢掉没提交的内容、储藏或没有分支的提交时，会停下或列出来。
- 你自己终端里的 Claude Code 和 Codex 也能用本程序：读取项目状态、看板、冲突和 CI，查历史，申请 Git 操作。会写明是谁、在看什么，能马上暂停。
- 可以让工位和对话实时跟随它们，看得出哪个在等你。默认关，打开之前列出会改哪个文件、加什么。
- 自带一个通用技能包，教它们怎么配合。
- 重的活排队做：`owo-git-agent queue -- 命令`。几个终端或智能体同时构建、测试时一次只跑一个，重要的先跑，等得久的往前排，空间不够时先等一等。

### 界面和系统

- 两套界面，功能相同：“玻璃”和“经典”。中文、英文、德文；浅色、深色、跟随系统；动效可以关闭；手机宽度也能用。
- 自己的窗口、托盘和系统通知，也可以用浏览器打开。可选开机自启。
- 标题栏写着版本和构建号，例如 `v1.0.0 (build 202612260030)`：版本号相同时，看它就知道装的是哪一次。“设置 → 关于”和 `owo-git-agent --version` 还写出代号和是哪个提交。
- “设置 → 关于”里可以给本程序加星：登录了 GitHub 点一下就行，没登录会带你去仓库页面。用过一阵后会问一次；登录后查到加过星的不问，也可以选“不再提示”。
- 从 GitHub 下载的是社区版（Community），每次打开时会提示只能用于个人学习和研究、不可商用。
- 每天自动检查一次新版本，告诉你更新了什么；打开“自动更新”后不再询问，等没人在用时自己装好。更新后第一次打开会说明多了什么。只安装有作者签名的版本，启动不了就换回原来的。
- 数据留在这台电脑上；你选用云端模型时，才会把相关内容发给它。没有统计和跟踪。源代码公开；社区版只能用于个人学习和研究，不可商用。

### 还没有验证的

- 安装包有 Windows 和 Linux 的，macOS 以后再提供。
- 在 Linux 上开发和日常使用。Windows 11 上实际试过安装、打开、签名密钥、登录 GitHub 和任务栏，其他功能只有自动测试。Windows 上没有系统认可的签名，第一次打开时会提醒来源不明。
- Claude、OpenAI、DeepSeek 等云端模型只用模拟的服务器测试过，ChatGPT 用真实账号登录成功过，还没有核对过提问和额度；“问 AI”用本地模型实际试过。Claude Code 还没有用真实账号跑过完整的任务。
- 新建、合并和发布等会改动 GitHub 的操作，只用模拟的 GitHub 测试过。
- 完整的限制见[设计文档](https://github.com/OwOTeam/OwO-Git-Agent/blob/main/docs/DESIGN.md)第 9 节。

### English summary

“Big Bang”, the first public release. OwO! Git Agent is a Git client that runs on your own computer, in English, Chinese and German.

- **All projects in one sidebar**, with groups, search, a file tree, a terminal and a view of the disk space they take.
- **See it before it happens.** Git operations run on a copy first. You see the graph before and after, conflicts and commits that would be lost, and then decide. Risky operations are backed up.
- **Merge or rebase?** Both are rehearsed, with a recommendation and the reason. Conflicts are explained without “ours” and “theirs”.
- **Secrets are found on your computer** before you commit or push, and in the whole history.
- **Previews and comparisons** for Markdown, images, PDF, Office files, archives and draw.io.
- **Work trees, submodules and packages**: what is there, what changes, and what would be lost.
- **GitHub and wikis**: CI, pull requests, releases and branch protection. You hear before a push whether a rule stops it.
- **A board** that reads your plan files and, if you allow it, your conversations with Claude Code and Codex. See what each of them does right now, and which one waits for you.
- **AI is optional**: Claude, OpenAI, DeepSeek or local models. Claude Code and Codex can work on tasks. Their Git commands are rehearsed first, and nothing is pushed without you.
- **A queue** for heavy commands, so that several agents do not build at the same time.
- Your data stays on your computer. Only if you choose a cloud model does it get what the question needs. No tracking. The source code is public; the Community edition is for personal study and research, not for commercial use.

There are packages for Windows and Linux; macOS will follow later. Used every day on Linux. On Windows 11, a person has tried installing, opening, signing keys and the taskbar; everything else there is only covered by automatic tests. The program is not signed for Windows, so it warns you at the first start.
