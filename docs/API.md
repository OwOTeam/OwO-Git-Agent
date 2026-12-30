# HTTP 接口

服务接口的前缀是 `/api/v1`。机器可读的契约是 [`api/openapi.json`](api/openapi.json)（OpenAPI 3.1，315 个路径、369 个操作）。它供同版本的界面、命令行和智能体接入使用，版本之间可能有不兼容的改动。

`crates/app/tests/contract.rs` 比对路由和错误码，`web/e2e/api.spec.ts` 用真实服务的回答校验结构。界面用 `web/src/api/` 的请求助手和类型，功能调用主要放在 `web/src/logic/` 和 `web/src/features/`。健康检查、命令行生成链接，以及智能体桥接和钩子的接口也列在契约里。

## 约定

- 业务 JSON 字段用 `snake_case`。结构化请求通常会拒绝未声明的字段。
- 字符串时间戳使用 UTC 的 RFC 3339，例如 `2026-12-24T09:30:00Z`。部分字段用 Unix 秒数或以秒计的时长，各节单独说明。
- JSON 请求体通常最多 16 MiB。`/agents/steps` 最多 512 KiB，`/agents/holds` 最多 4 MiB。上传发布附件边收边转发。
- 可以带 `X-Request-Id`（8 到 64 个字母、数字或 `-`）；不带就自动生成。回答头、错误和日志里是同一个编号。

## 访问

- `/health` 和 `/session` 无需 Bearer 令牌。常规接口需要 `Authorization: Bearer <页面令牌>`。`/mcp` 接受页面或运行中的任务令牌，`/git-wishes` 只接受该任务本轮的 Git 专用令牌。`/agents/steps` 和 `/agents/holds` 各用专用的钩子凭据。
- `Host` 必须是 `127.0.0.1`、`localhost` 或 `[::1]` 加服务实际端口。有 `Origin` 时，它必须是上述地址的 `http://` 形式。

## 错误

```json
{
  "code": "30103_git_dirty",
  "message": "…",
  "trace_id": "9f2c4e0b7a1d5c38",
  "details": [{ "text": "Git 的原文" }]
}
```

`message` 是英文，供日志和其他程序使用；界面按 `code` 显示译文。`details` 可能为空。第一位数字说明问题在哪里，状态码由它决定：

| 编号 | 问题在哪里 | 状态码 |
| --- | --- | --- |
| `0xxxx` | 本程序或本机 | 500 |
| `1xxxx` | 访问权限 | 401、403 |
| `2xxxx` | 请求本身；`204xx` 起是没有找到 | 400、404 |
| `3xxxx` | 项目当前的状态不允许 | 409 |
| `4xxxx` | 模型等外部服务 | 502 |

全部错误码在 `crates/domain/src/codes/`，编号的含义不再改变。`key_unreadable` 表示密钥可能有，只是现在读不到，可以再试；`ai_key_missing`、`github_signed_out` 和 `chatgpt_signed_out` 只在确定没有时返回。Git 原文到错误码的对应在 `crates/domain/src/failure.rs`。

## 重复请求

契约标注 `Idempotency-Key` 的 `POST` 接受长度为 8 到 64 字节的键。同一键在缓存中保留最多 10 分钟，重发同一地址和请求体会得到首次回答，换地址或请求体则返回 `20003_key_reused`。缓存通常最多留 1,000 项，满时先丢掉最早完成的一项。服务器错误会从缓存移除，`POST /feedback` 除外，因为公开 Issue 可能已经发出。

## 先演练，再执行

会改动仓库的操作，界面先调用 `POST /projects/{id}/forecast`。它在副本里试一遍，返回会变成什么样，以及代表当前状态的 `seen`。用户同意后，执行的请求带上 `X-Rehearsed: <seen>`；期间分支、标签、储藏或改动的文件清单变了，就返回 `git_state_changed`，什么也不做，需要重新演练。不带这个请求头时不核对。会盖掉被 Git 忽略的文件时，预演和执行都返回 `git_would_replace_ignored`，`details` 里是文件名，什么也不做；内容相同的不算。哪些操作支持它，看契约里引用了 `Rehearsed` 的那些。

## 分页

`GET /projects/{id}/commits` 返回 `{ commits, next_cursor }`，每页默认 100 条，最多 200 条。`next_cursor` 为 `null` 表示没有更多，否则原样作为 `cursor` 传回。翻页期间分支有变化时返回 `cursor_expired`，需要从头读取。

## 服务

| 方法与路径 | 内容 |
| --- | --- |
| `GET /health` | `{ app, version, build }`，无需登录；`build` 是构建号 |
| `POST /session` | `{ code }` → `{ token }`，代码只能用一次 |
| `POST /links` | `{ path? }` → `{ url }`，可顺便添加项目 |
| `POST /quit` | 停止服务 |
| `GET /settings`、`PUT /settings` | 读取和保存整份设置，省略的字段取默认值 |
| `GET /online-picture?address` | 文档里的一张网络图片，最大 10 MB，只放在内存里。`online_pictures` 没有打开时返回 `pictures_off`；本机和局域网的地址返回 `picture_refused` |
| `GET /folders`、`POST /folders/{name}/open` | 数据和设置所在的文件夹；在文件管理器中打开 `data`、`settings` 或 `boards`（看板所在的文件夹） |
| `POST /leaks/alarms` | 桌面窗口传 `{ language }`，取走待显示的历史密钥提醒 `[{ project, title, text }]`。取走后由该窗口发通知 |

### 程序本身

| 方法与路径 | 内容 |
| --- | --- |
| `GET /update` | 正在运行的版本、上次检查的时间、发现的新版本 `found`、上次安装的结果 `result`、这个程序能不能自己更新 `replaces_itself`（macOS 上不能）、能否自动安装 `found`：`can_install`、进度 `progress` 和没装成的原因 `problem` |
| `POST /update/check` | 马上问一次 GitHub，返回同上 |
| `POST /update/seen` | 用户已经看到新版本或安装结果，不再提醒 |
| `POST /update/install` | 开始下载，等没有任务后替换并重启；马上返回，进度从 `GET /update` 读取。不能安装时返回 `update_not_possible` |
| `DELETE /update/install` | 取消。已经开始替换时没有作用 |
| `GET /unfinished` | `{ reasons }`：现在停止服务会打断什么：`git`、`answers`、`tasks`、`terminals`，以及窗口里没保存的文字 `text` |
| `GET /autostart`、`PUT /autostart` | `{ available, on }`；请求是 `{ on }`。只有装好的程序才能设置 |

`progress.stage` 依次是 `downloading`（`received`、`total`）、`waiting`（`reasons` 可以是 `git`、`answers`、`tasks`、`terminals` 或 `page`）和 `restarting`。之后连接会断开几秒。看得见的页面或有未保存文字的页面会在请求里带 `x-owo-visible`，这时不会自动安装。桌面窗口还会带 `x-owo-unsaved: yes` 或 `no`，说明有没有没保存的文字。

## 项目

| 方法与路径 | 内容 |
| --- | --- |
| `GET /projects` | `{ projects, trees, parts, sublime_merge }`。`trees` 是这些项目的其他工作目录（worktree）：`{ parent, project, branch, task }`，`project.id` 能用在所有 `/projects/{id}` 的接口里，但它不在项目列表中。`parts` 是列表里属于另一个项目的子模块：`{ project, parent }` |
| `POST /projects` | `{ paths }` → 逐个结果 `[{ path, repo, error, known }]`。`known` 表示它本来就在列表里，`repo` 是原来那一项，没有改动；按仓库的真实位置判断，所以链接、结尾的斜杠和里面的子文件夹都认得出 |
| `GET /projects/summaries` | 所有项目的状态摘要，含 `head`（空仓库为 `null`）、`upstream_gone` 和 `has_remotes`，供项目与分组菜单决定可用的同步操作 |
| `GET /projects/standings` | GitHub 上的项目：公开或私有、所有者、`relation`（`own`、`organization`、`external` 或 `null`）、`fork_of`。没有登录时是空列表 |
| `PUT /projects/{id}` | 保存完整项目条目。可改名称、分组、置顶、图标、Wiki、模型、任务检查命令和技能包许可；`id`、`path` 必须与原条目一致。`ai_policy` 管模型读取，`agent_policy` 管派任务，各自默认 `ask` |
| `DELETE /projects/{id}` | 从列表移除并返回该项；不碰文件夹 |
| `POST /projects/restore` | 放回刚移除的项 |
| `POST /projects/{id}/folder` | 在文件管理器中打开 |
| `POST /discover/folder` | `{ folder }` → `[{ path, added }]`。`folder` 可以用 `~` 开头。里面没有仓库、它自己又在某个仓库里时，返回那个仓库 |
| `POST /discover/dropped` | 拖进窗口的文件或文件夹在哪里：`{ name, folder, size?, modified?, children? }` → `[{ path, repository }]`。浏览器不提供路径，所以按名称、大小和修改时间查找，最多 4 秒 |
| `GET /discover/sublime-merge` | `{ projects: [{ path, added }], missing }`，来自 Sublime Merge。`missing` 是列表里另外还有几个，但文件夹里现在没有仓库，例如硬盘没插上 |
| `POST /takeover/look` | `{ folder }` → `{ path, obstacle, branch }`：能不能在这个文件夹里执行 `git init`，不改动它。`obstacle` 为 `null` 或 `{ code, repositories }`，`code` 是 `takeover_…` 之一；`branch` 是建议的默认分支名 |
| `POST /takeover` | `{ folder, branch }` → 新的项目。重新检查一遍再执行 `git init`，不提交；有障碍时返回对应的 `takeover_…` |

## 仓库（前缀 `/projects/{id}`）

| 方法与路径 | 内容 |
| --- | --- |
| `GET /status` | 分支、上游、改动、冲突、进行中的操作。合并时若能读到默认标题，`merge_title` 是合并说明的首行。`has_remotes` 表示至少配置了一个远程仓库，`upstream_gone` 表示本地已知道跟踪的分支不存在。`submodules` 说明项目里有没有子模块。改动里的子模块带 `submodule: { commit, changes, untracked }` |
| `GET /files` | `{ files, truncated }`：Git 跟踪的和没被忽略的文件，最多 50,000 个 |
| `GET /diff?path&staged&untracked` | 一个文件的差异。是子模块时 `submodule` 为 `{ path, from, to }`，其他差异接口也一样；中间的提交用 `/submodules/commits` 读 |
| `GET /content?path&place&commit` | 一个版本的原始字节，类型总是 `application/octet-stream`。`place` 为 `folder`、`staged` 或 `commit`；上限 100 MB，超过返回 `too_large`，没有这个文件返回 `file_missing` |
| `GET /facts?path&place&commit&entry&md5` | `{ size, md5 }`：给太大、无法显示的文件用，没有大小上限。`md5=false` 时只取大小，立刻返回；`md5=true` 要读完整个文件，断开连接就停止。`entry` 是压缩包里的路径，密码同下 |
| `POST /play` | `{ path }`，用系统播放器打开文件夹里的声音或影片。其他后缀、链接和项目外的路径返回 `bad_path` 或 `file_missing`；没有程序能打开时返回 `open_failed` |
| `GET /archive?path&place&commit`、`GET /archive/file?…&entry` | 压缩包里的文件列表，和其中一个文件的原始字节。密码放在请求头 `x-archive-password`（UTF-8，百分号编码），不放在地址里，因为地址会进日志。需要密码时返回 `archive_password_needed`，不对时返回 `archive_password_wrong`。最多列出 2 万个文件，解开后超过 2 GB 返回 `archive_too_large` |
| `POST /edit` | `{ path, first, old, new }`：把从第 `first` 行起的 `old` 换成 `new`，行内不含换行符。文件里不是 `old` 时返回 `file_changed` |
| `POST /stage`、`POST /unstage` | `{ paths }` |
| `POST /hunk` | `{ path, fingerprint, unstage }`；内容已变时返回 `git_outdated_view` |
| `POST /discard` | `{ tracked, untracked, with_undo?, undo? }` → `{ moved_to, submodules, backup?, trash? }`，撤销时返回 `{ blocked }`。`submodules` 是其中的子模块，它们不会变，要用 `/submodules/update` |
| `GET /commits?all&search&path&cursor&limit` | `{ commits, next_cursor }`，每页最多 200 |
| `GET /commit-count?all` | `{ commits, shallow }`：上面的列表不搜索时一共有多少个提交。`shallow` 表示是浅克隆，实际至少这么多 |
| `POST /commits` | `{ message, amend, accepted }` → `{ id }`。`accepted` 是用户看过并同意的：`/secrets/check` 的和 `/submodules/turns` 的编号 |
| `GET /commits/{commit}` | 详情和文件列表 |
| `GET /commits/{commit}/diff?path&old_path` | 与第一个父提交的差异 |
| `GET`、`POST /branches` | 列表；新建并切换 `{ name, start? }` |
| `POST /branches/switch` | `{ name, remote }` |
| `POST /branches/delete` | `{ name, force }` |
| `POST /fetch`、`POST /pull` | pull 只快进，两边都有新提交时返回 `git_diverged`。有几个远程时逐个获取，一个失败时其余的继续。进行到哪了，见[正在传的](#正在传的) |
| `POST /push` | `{ mode: "normal" \| "force_with_lease" }` |
| `POST /forecast` | `{ does, … }` → `{ seen, nothing, rehearsal, to, pending? }`：演练一个操作，不改动仓库。`nothing` 表示什么都不会发生；没有操作、用户关掉这种演练或还没决定如何处理未暂存的冲突结果时，`rehearsal` 为 `null`；`to` 是推送的目标，一个地址一项：`{ remote, url, branches, github, public, rules }`，不推送时为空；`public` 为 `null` 表示查不到。`rules` 是 GitHub 的规则会怎样，每个分支一项：`{ branch, told, obstacles }`，标签的 `branch` 为空。每一条的 `verdict` 为 `blocked`、`maybe` 或 `excepted`；`told` 为 `nothing` 表示 4 秒内没有查到，`part` 表示这个账号看不全。只是提醒，不影响执行。演练里的 `submodules` 是之后会换提交的子模块，`unpushed` 是别人还下载不到的子模块提交；后者在关掉推送的演练时也会给 |
| `GET /readers` | 谁看得到从这个项目推送的内容：`local`（没有远程）、`private`、`unknown`（查不到）或 `public` |
| `GET /integrate?source` | 预演 merge 和 rebase，返回 `seen` 和合并后的文件改动 `merge_files` |
| `GET /integrate/diff?source&path&old_path` | 相对当前提交的合入差异，重命名时带原路径，可用 `X-Rehearsed` 核对预演状态 |
| `GET /integrate/rules?source` | 之后推送时，GitHub 的分支规则会不会挡：`{ branch, told, merge, rebase }`，后两项各是一份 `obstacles`，和 `/forecast` 的相同；快进看 `merge`。推送不去 GitHub 时为 `null`。要问 GitHub，所以和预演分开 |
| `POST /integrate` | `{ source, strategy, autostash }` → `{ result: "done" \| "conflicts" }` |
| `POST /operation` | `{ step: "continue" \| "skip" \| "abort", message?, decision?, accepted? }` → 同上 |
| `GET /conflicts` | 操作、两侧说明、冲突文件 |
| `GET /conflicts/file?path` | 拆分后的冲突块和 `version`。是子模块时没有冲突块，`submodule` 为 `{ ours, theirs, open }`：两边各自的提交，和文件夹里现在打开的那个；移除了或没下载就是 `null` |
| `POST /conflicts/resolve` | `{ path, resolution: { texts, version } }` 或 `{ path, whole: "ours" \| "theirs" \| "delete" \| "as_is", version? }`；文件和 `version` 不同时返回 `file_changed`。对子模块只改项目记录的提交，`as_is` 记录现在打开的那个 |
| `POST /conflicts/reopen` | `{ path }`，恢复冲突重新处理 |
| `GET`、`POST /stashes` | 列表；收起 `{ message }`，包含未跟踪文件 |
| `POST /stashes/{index}/apply` | 取回 → `{ result }` |
| `DELETE /stashes/{index}` | 删除，保留备份 |
| `GET /backups`、`POST /backups/{backup}/restore` | 列表附带本地分支是否存在 `branch_exists` 和最近 20 份的文件 `files`（未确认时为 `null`），按文件的 `commit`、`path` 读取备份内容。恢复前用 `/forecast` 演练 `{ does: "restore", backup: id }`，执行时带上 `X-Rehearsed`。放弃的文件有重叠改动时返回 `git_would_overwrite` 和文件名 |

**继续操作**

先向 `/forecast` 发送 `{ does: "step", step: "continue", message?, decision? }`。只有完成合并时可以传 `message`，传了就不能为空白。
继续合并、变基或摘取时，如果有冲突文件已解决但还有未暂存的修改，即使关闭演练也会收到 `pending: { paths, version }`。让用户选择后，把原样的 `pending` 放入 `decision: { pending, stage }` 再演练一次。`stage: true` 先暂存这些文件，`false` 只提交暂存版。
确认后向 `/operation` 发送同样的 `step`、`message`、`decision`，把最后一次演练的 `seen` 填入 `X-Rehearsed`，`accepted` 和提交时相同。缺少必要的选择会返回 `git_outdated_view`，文件清单或版本变了会返回 `git_state_changed`。放弃操作时，界面用预演里 `rehearsal.after` 的已暂存和未暂存文件说明哪些改动可能留下。

**撤销放弃**

放弃时传 `with_undo: true`，响应会多出 `backup`（已跟踪文件的备份提交）和 `trash`（新文件的存放目录编号），没有对应内容时值为 `null`。
向 `/discard` 发送路径清单和 `undo: { backup?, trash? }`，先检查哪些路径无法恢复。恢复已跟踪的路径时需要 `backup`，恢复未跟踪的路径时需要 `trash`。确认后在 `undo` 中加上 `apply: true`，服务重新检查，只有 `blocked` 为空才恢复所选文件。

### 回看和改写（前缀 `/projects/{id}`）

| 方法与路径 | 内容 |
| --- | --- |
| `GET /commits/{commit}/branches` | 历史里包含这个提交的分支，最多 200 个 |
| `GET /blame?path&commit` | 逐行作者 `{ blocks, cut }`；不写 `commit` 时是文件夹里的内容 |
| `GET /reflog` | 这台电脑上的操作记录，最多 200 条 |
| `GET /contributors?zone&offset` | `{ people, others, commits }`，按时区名或偏移分钟数分周，默认 UTC，最多 100 人 |
| `GET /storage` | 重新统计占用的空间：总量、按 Git 的四种身份、所在磁盘、最大的 50 个文件、同一仓库的其他工作树、第一层文件夹 |
| `GET /storage/folder?path=` | 上次统计时某个文件夹里的内容，最多 40 项，其余合计 |
| `GET /packages` | 项目用到的依赖包，只读项目里的文件，不联网：每个锁文件一组，写明名称、版本、许可、直接用还是带进来的、是不是只在开发时用、安装时会不会运行脚本；`null` 表示文件里没有写。读不了的文件在 `troubles`，还不支持的在 `others`；最多 200 组，没列出的组数在 `left_out`。6 秒内没读完就回答错误码 973 |
| `GET /trees` | 同一仓库的全部工作目录，主文件夹在最前：路径、分支、改动的文件数、锁定的原因、是不是任务建的、文件夹还在不在 |
| `POST /trees` | `{ folder, start }` → 新的工作目录。`start` 是 `{ of: "branch", name, remote }`、`{ of: "new", name, start }` 或 `{ of: "commit", commit }` |
| `GET /trees/suggestion?branch=` | `{ folder }`：主文件夹旁边一个还不存在的位置 |
| `GET /trees/{tree}/size` | `{ size, ignored }`，每次重新统计 |
| `GET /trees/{tree}/farewell` | 删除它会丢掉什么：改动、不在任何分支里的提交（最多 50 个，`more_commits` 说明还有没有）、忽略的文件（最多 200 个）、只在子模块里有的内容（`{ path, commits, files, backups, ignored, more_ignored, state }`）、里面的其他仓库。不改动任何东西 |
| `POST /trees/{tree}/delete` | 删除这个文件夹，分支留着；改动和不在分支里的提交先存进备份。请求头 `X-Rehearsed` 带上 `farewell` 给的 `seen` |
| `PUT /trees/{tree}/lock` | `{ reason }`：锁定，原因可以为空。`null` 或省略 `reason` 会解除锁定 |
| `POST /trees/forget/look` | `{ trees }` → `{ seen, trees, submodules }`：清理这些记录会丢掉什么。`trees` 是真的不在了的，`submodules` 是只在这些记录里的子模块内容。不改动任何东西 |
| `POST /trees/forget` | `{ trees }`：清理文件夹已经不在的记录。还在的、锁定的和属于任务的不动。会丢东西时，请求头 `X-Rehearsed` 要带上 `look` 给的 `seen`，否则返回 `git_state_changed`，全部不动 |
| `GET /submodules` | 每个子模块：该在哪个提交、现在在哪、`standing`（没下载、一致、更旧、更新、分叉、比不出来、有冲突）、真正会联系的地址、为什么不能更新。不联网 |
| `POST /submodules/update` | `{ submodules: [{ path, commit, url }] }` → 每个的结果 `{ path, error, detail, kept, inner }`。`commit` 和 `url` 是用户看到的那个；有一个对不上就返回 `git_state_changed`，全部不动。之后一个失败不影响其他的 |
| `GET /submodules/turns` | 现在提交的话，哪些子模块会离开记录的提交。`id` 放进提交的 `accepted`，没有就返回 `submodule_goes_back` |
| `GET /submodules/commits?path&from&to&task` | 子模块两个提交之间有什么：`{ standing, more, gone }`，两边各最多 50 个提交。本机比不出来时 `standing` 是 `unknown`。带 `task` 时先看任务的文件夹。不联网 |
| `POST /submodules/address/look` | `{ url, path? }` → `{ address, written, elsewhere, problem }`：输入的地址最后会联系哪里，或者为什么不能用。不联网。`path` 是已有的子模块 |
| `POST /submodules/add` | `{ url, seen, path, branch? }` → `{ path }`：下载并暂存。`seen` 是上一条给用户看过的 `address.url`，对不上就返回 `git_state_changed`。失败时什么都不留下 |
| `POST /submodules/open` | `{ path }` → 项目：把子模块加进项目列表，已经在列表里就原样返回。分组和主项目相同，AI 许可单独问。没下载时返回 `folder_missing` |
| `PUT /submodules/address` | `{ path, url, seen }`：把新地址写进 `.gitmodules` 并暂存。不联网 |
| `POST /submodules/newest` | `{ path, url }` → `{ branch, commit, open, standing, more, gone }`：问服务器最新的提交在哪，文件不变。`url` 是用户看过的地址 |
| `POST /submodules/advance` | `{ path, from, to }` → `{ kept }`：换到 `to` 并暂存。`from` 是用户看到的现在的提交 |
| `GET /submodules/farewell?path` | 移除以后会失去什么：`{ seen, changes, ignored, more_ignored, unpushed }`。文件夹里还有备份不了的内容时返回 `submodule_holds_repositories` |
| `POST /submodules/remove` | `{ path }`，带 `X-Rehearsed`：删除文件夹并暂存。改动先进子模块自己的备份，历史留在 `.git/modules`。它或里面的文件夹还在项目列表里时，这个接口和 `farewell` 都返回 `tree_listed` |
| `GET /compare?from&to&direct` | `{ ahead, behind, commits, files }`，文件默认从共同祖先算起，`direct=true` 时直接比较两端 |
| `GET /compare/diff?from&to&path&old_path&direct` | 其中一个文件的差异 |
| `POST /pick`、`POST /revert` | `{ commit }` → `{ result }` |
| `POST /reset` | `{ commit, mode: "soft" \| "mixed" \| "hard" }` |
| `GET /tidy` | 还没推送、可以整理的提交 `{ head, commits, more }`，旧的在前 |
| `POST /tidy` | `{ head, steps: [{ commit, action: "keep" \| "join" \| "drop", message? }], autostash? }` → `{ result }`。`head` 已变时返回 `git_history_changed` |
| `GET /ignore` | `{ files: [{ place, path, text }], without_effect, more }`：各处的忽略规则，和符合规则但早已跟踪的文件。`place` 为 `project`（项目里的 `.gitignore`）、`copy`（`info/exclude`）或 `user`（`core.excludesFile`，只读） |
| `PUT /ignore` | `{ place, path, old, new }`：写入整份规则。文件里不是 `old` 时返回 `file_changed`，换行符保持原样 |
| `POST /ignore/trial` | `{ place, path, text }` → `{ more, less, kept }`：演练，说明会多忽略和少忽略哪些文件，不写入。`kept` 是新规则也写到、但已跟踪所以不生效的文件 |
| `GET /ignore/files?folder` | `{ paths, more }`：被忽略的文件；文件夹以 `/` 结尾，算一项。带 `folder` 时只列它的下一层 |
| `GET /ignore/reason?path` | `{ reason: { path, source, line, rule } \| null }`：是哪条规则。文件夹的路径以 `/` 结尾 |
| `GET /ignore/choices?path` | `[{ place, path, text, rules: [{ scope, folder, rule, text }] }]`：忽略一个新文件或文件夹（以 `/` 结尾）时可用的规则和可以写进的文件。外面的每层文件夹各有一条规则，从外到里，用 `folder` 区分。文件已跟踪，或文件夹里只有已跟踪的文件时，返回 `git_already_tracked` |
| `GET /first-commit` | `{ rules, suggestions, files, size, repositories }`：第一次提交之前要决定的事。`rules` 是现有的 `.gitignore`，`suggestions` 是建议忽略的内容 `[{ reason, name, rules, files, size }]`，`files` 和 `size` 是现在提交会有多少，`repositories` 是里面自带仓库的文件夹 |
| `POST /ignore/untrack` | `{ paths, dry }` → `{ paths }`：停止跟踪，本机文件保留。`dry` 为 `true` 时只演练。其中有不符合规则的文件时返回 `git_outdated_view` |
| `POST /secrets/check` | `{ before, names?, place?, path? }` → `{ findings, more, unread, failed }`：提交或推送前可能是密钥的内容，不改动任何东西。`before` 为 `commit`、`amend`、`push`、`push_tags`（带 `names`）、`commit_wiki`（带 `place`）、`push_wiki` 或 `commit_file`（带 `path`）。只返回位置、种类和开头几个字符，不返回密钥 |
| `GET·POST /secrets/marks` | 用户标为“不是密钥”的内容；`{ marks: [{ id, path, kind }] }` 增加 |
| `POST /secrets/marks/remove` | `{ ids }`：以后重新提醒 |
| `GET·PUT /secrets/hook` | `{ state, path }`；`{ on }` 写入或删除 Git 钩子。已有别的钩子时返回 `hook_taken`，不覆盖 |
| `GET /leaks` | 历史里的密钥：`{ looked_at, fetched_at, busy, progress, failure, shallow, unread, leaks, more }`。每一条有种类、位置、谁可能看到（`reach`）和处理结果（`answer`），不返回密钥。`progress` 不为 `null` 或 `failure` 有值时，表示没有查完 |
| `POST /leaks/check` | 在后台查找还没有看过的提交，马上返回。`POST /api/v1/leaks/check`（没有项目前缀）查所有项目 |
| `PUT /leaks/{leak}` | `{ answer }`：`replaced`、`not_secret`、`later`（到明天为止）或 `open`。找不到时返回 `leak_not_found` |
| `GET /github/protection` | GitHub 自己有没有打开密钥扫描和推送保护；不在 GitHub 上或没有登录时为 `null`。只读，不改设置 |

### 远程（前缀 `/projects/{id}`）

| 方法与路径 | 内容 |
| --- | --- |
| `GET`、`POST /remotes` | 列表，地址里的密码不返回；添加 `{ name, url }` |
| `POST /remotes/change` | `{ name, new_name, url? }`；`url` 为 `null` 时保留原地址 |
| `POST /remotes/remove`、`POST /remotes/prune` | `{ name }`；去掉连接，或清理服务器上已删除的分支 |
| `POST /branches/rename` | `{ name, new_name }` |
| `POST /branches/upstream` | `{ name, upstream }`；`upstream` 为 `null` 时取消对应 |
| `POST /branches/delete-remote` | `{ name }`，例如 `origin/old`，从服务器删除 |

### 终端（前缀 `/projects/{id}/terminals`）

`GET /terminal-shells` 返回 `{ available: [{ id, name }], system, preferred }`。`system` 是跟随系统时使用的名称，查不到时为 `null`。`preferred` 为 `null` 时跟随系统。用 `PUT /terminal-shells` 发送 `{ shell }` 保存清单里的编号，传 `null` 恢复跟随系统。返回更新后的清单。

| 方法与路径 | 内容 |
| --- | --- |
| `GET`、`POST` | 列表；新建 `{ columns, rows, shell? }`。可用的 `shell` 编号只影响这一次，省略或传 `null` 时用设置。终端条目是 `{ id, running, shell, fallback }`，其中 `shell` 是实际启动的名称。保存的程序已卸载时按系统启动，新建的回应里 `fallback` 为 `true`。超过上限返回 `too_many_terminals` |
| `GET /{terminal}/output?from` | 从第 `from` 个字节起的输出，类型 `application/octet-stream`，一直连着，终端结束时才结束 |
| `POST /{terminal}/input` | `{ text }`，按发送的顺序写入 |
| `POST /{terminal}/size` | `{ columns, rows }` |
| `DELETE /{terminal}` | 结束 |

保存或临时选择清单外的编号返回 `bad_request`。服务启动前重新检查本机清单，选择字段只接受编号。

### 图标、标签和签名（前缀 `/projects/{id}`）

| 方法与路径 | 内容 |
| --- | --- |
| `GET /logo` | `{ candidates, path, undecided, language }` |
| `GET /logo/picture?path` | 项目内的图片，最大 1 MB |
| `GET`、`POST /tags` | 列表；创建 `{ name, target?, message?, sign }`，`sign` 必填 |
| `GET /tags/remote?remote` | 一个远程上的标签，没写名字就是主要的那个 `{ remote, tags, checked_at, problem }`，`tags` 是 `[{ name, id, commit, subject }]`。没有远程，或者有几个但都不叫 `origin` 又没写是哪个时，`remote` 为 `null`，不联网；没查到时 `problem` 写明原因，`tags` 和 `checked_at` 是上次的结果，从来没查到过就是空的。`subject` 为 `null` 表示本机没有这个提交 |
| `POST /tags/sign` | `{ name }`，换成同一提交、同一说明的签名标签 |
| `POST /tags/delete`、`POST /tags/restore` | 删除返回 `{ name, id }`，原样传回即可恢复 |
| `POST /tags/push` | `{ names, remote?, allow_unsigned? }`；有未签名的标签时返回 `tag_unsigned` |
| `POST /tags/fetch` | `{ names, remote? }`，从一个远程取回标签；本机已有的同名标签不会被覆盖 |
| `GET /signatures?ids` | 用本机密钥检查提交和标签，逗号分隔，最多 200 个 |
| `GET /signatures/github?ids` | GitHub 的结论；没有签名或 GitHub 上没有的对象不返回 |

## Wiki（前缀 `/projects/{id}/wiki`）

`place` 为 `project`（项目里的文件夹）或 `github`（GitHub 的 wiki 仓库），除 `/sync` 外都要带。路径都从 wiki 的文件夹算起。

| 方法与路径 | 内容 |
| --- | --- |
| `GET ?place` | `{ place, folder, folders, pages, changed, on_github, url, here, ahead, behind }`。`here` 为 `false` 表示 GitHub 的 wiki 还没取到本机 |
| `GET /file?place&path` | 页面或图片的原始字节，规则同 `/content` |
| `POST /pages` | `{ place, name, text }` → `{ path }`。空格变成连字符，不写扩展名就是 `.md`；已存在返回 `git_exists`，名称不能用返回 `bad_page_name` |
| `PUT /pages` | `{ place, path, old, new }`，`old` 是用户看到的整页；文件里不是它时返回 `file_changed` |
| `POST /pages/rename` | `{ place, path, name }` → `{ path }`；不改其他页面里的链接 |
| `POST /pages/delete` | `{ place, path, text }`，内容不一致时拒绝。撤销就是用同样的内容再新建 |
| `POST /commit` | `{ place, message }` → `{ id }`，只提交 wiki 的文件夹 |
| `POST /sync` | 取到本机，或与 GitHub 互相同步。GitHub 上没有时返回 `wiki_missing`；两边改了同一处返回 `wiki_conflict`，本机保持原样 |

## GitHub 上的仓库（前缀 `/projects/{id}/github`）

项目的远程仓库不在 github.com 时返回 `not_on_github`，`details` 里是主机名；没有远程仓库时 `details` 为空。没有登录返回 `github_signed_out`。游标原样传回即可。

| 方法与路径 | 内容 |
| --- | --- |
| `GET /github/owners`（无前缀） | 账号和它的组织 `[{ login, organization }]` |
| `GET`、`POST` | 仓库信息；新建 `{ owner, name, description?, private, ssh?, push?, accepted? }` → `{ url, pushed, error, detail }`。`push` 默认为 `true`；为 `false` 时只新建并关联，不推送。推送失败不影响仓库已建好 |
| `GET /readme?path` | 不带 `path` 时读默认 README，没有时返回 `null`。返回 `{ path, text, language, others: [{ path, language }] }`。文件名看不出语言时 `language` 为 `null`，同目录读不到时 `others` 为空。带 `path` 时读取 `others` 中的一份，服务重新核对清单，路径未列出时返回 `bad_path`。`others` 始终相对默认 README |
| `GET /file?path` | 默认分支上一个文件的原始字节，给 README 里的图片用；上限 20 MB，含有 `..` 的路径返回 `bad_path` |
| `GET /runs?branch&cursor`、`GET /runs/{run}` | 运行；一次运行的任务和步骤 |
| `POST /runs/{run}/rerun`、`/cancel` | `{ only_failed }`；停止 |
| `GET /jobs/{job}/log` | `{ lines: [{ kind, text }], truncated }`，去掉时间和颜色，最多最后 5000 行 |
| `GET /workflows`、`POST /workflows/{workflow}/start` | 列表；`{ branch }` → `{ run }` |
| `GET`、`POST /releases` | 列表；新建 `{ tag, title, notes, draft, prerelease }`。标签不在 GitHub 上时返回 `release_tag_missing` |
| `POST /releases/notes` | `{ tag }` → `{ title, notes }`，由 GitHub 列出改动 |
| `PUT`、`DELETE /releases/{release}` | 修改或发布；只能删除草稿 |
| `PUT /releases/{release}/assets?name` | 请求体就是文件，必须带 `Content-Length` |
| `GET /issues?state&cursor`、`POST /issues` | 列表；新建 `{ title, body? }` → `{ number }` |
| `GET /issues/{number}`、`POST /issues/{number}/state` | 详情和最近 50 条评论；`{ verb: "complete" \| "dismiss" \| "reopen" }` |
| `POST /issues/{number}/comments` | `{ body }`，PR 也用这个 |
| `GET /pulls?state&cursor`、`POST /pulls` | 列表；新建 `{ head, base, title, body?, draft? }`。当前分支有没推送的提交时返回 `branch_not_pushed` |
| `GET /pulls/{number}` | 详情、检查、评审、评论、能否合并 |
| `POST /pulls/{number}/merge` | `{ method, commit, delete_branch? }` → `{ branch_deleted }`。`commit` 不再是最后一个提交时返回 `github_outdated` |
| `POST /pulls/{number}/state`、`/ready` | `{ open }`；结束草稿 |
| `GET /branch-rules?branch` | GitHub 对一个分支的要求：`{ branch, sets, older, resting, repeated, removed, manages, pages }`。`sets` 是正在生效的规则集，`older` 是旧的分支保护，`resting` 是停用或试运行的规则集。`older.sight` 为 `part` 时只有一部分，为 `hidden` 时 GitHub 说受保护、但没有说是什么。每条规则带 `exception`：这个账号能不能例外。分支可以还不存在。`repeated` 是旧保护和规则集都有的要求，`removed` 是在本程序里删掉、还能重新建立的规则集。套餐不支持时返回 `branch_rules_plan`。只读 |
| `GET /branch-rules/form?branch&set?` | 修改一个规则集时能改哪些、现在是什么；不带 `set` 时给出新建的推荐设置。`others` 是这里不能改、会原样保留的规则；`names` 是已经用掉的名称；`checks` 是最近运行过的检查，没查到时为 `null`。看不全的规则集返回 `branch_rules_incomplete`，组织或企业的返回 `branch_rules_elsewhere` |
| `POST /branch-rules/preview { branch, plan }` | 比较这个分支现在和改后的规则，不改任何东西。`plan.does` 是 `create`、`change`、`switch`、`delete` 或 `restore`。`before` 和 `after` 把对这个分支生效的全部规则合在一起算，以最严的为准。`warnings` 是会把自己挡在外面的情况。新建和修改至少要有一条规则，否则返回 `bad_request` |
| `POST /branch-rules/change { branch, plan, seen }` | 照预览执行，对仓库里所有人生效。`seen` 来自预览；GitHub 上的规则变过时返回 `branch_rules_changed`，什么也不写。`works` 说 GitHub 有没有让它对这个分支生效，`as_shown` 说存下来的和预览是否一致，`kept` 用来恢复成之前的内容。断线时不重发 |
| `GET /pulls/{number}/rules` | GitHub 说不能合并时，是哪些规则没有满足：`{ branch, told, obstacles }`，和 `/forecast` 的 `rules` 相同；`reviews` 是这个 PR 还差的批准。只读 |
| `GET /protected-branches` | `{ remote, branches, more }`：受保护的分支名，不管是哪一种保护；`remote` 是这个仓库在本机的名称，例如 `origin`。只读 |

## 签名与 GitHub

| 方法与路径 | 内容 |
| --- | --- |
| `GET`、`PUT /signing?project` | 生效的设置；修改 `{ scope: "all" \| "project", key, sign_commits, sign_tags }` |
| `POST /signing/keys` | `{ name, email, passphrase }` → `{ fingerprint }` |
| `GET /signing/keys/{fingerprint}/public` | `{ public_key }` |
| `GET /github` | 账号、权限、账号里的密钥、进行中的登录；`system` 是服务所在的系统，`gh_installed` 是有没有找到 `gh` |
| `DELETE /github` | 在这台电脑上退出 `gh` 的登录，终端里的 `gh` 也一起退出；填写的令牌不动。重复执行没有影响；`gh` 没照做时返回 `github_logout_failed`，并附上它说了什么 |
| `POST`、`DELETE /github/login` | 开始登录 → `{ code, url }`；取消 |
| `PUT`、`DELETE /github/token` | 检查并保存令牌；删除 |
| `POST /github/keys` | `{ fingerprint }`，把公钥添加到账号 |
| `GET /github/star` | 当前账号有没有给本程序加星 → `{ starred }`；没有登录时为 `null`，也不联网 |
| `PUT /github/star` | 给本程序加星 → `{ first, number }`：`first` 表示第一次从这里加（取消再加不算），`number` 是第几颗，查不到时为 `null`。重复执行没有影响。只能是本程序自己的仓库；令牌没有这个权限时返回 `github_refused` |
| `DELETE /github/star` | 取消加星。重复执行没有影响 |
| `GET /keepsake` | 加星以后留在办公室里的星星和猫头鹰 → `{ has_star, put_away }`，不联网 |
| `PUT /keepsake` | `{ put_away }`，收起来或重新摆出来 |
| `POST /keepsake` | 用户说已经在 GitHub 网页上加过了 → 同 `PUT /github/star`，`number` 总是 `null` |

### 反馈

| 接口 | 请求与结果 |
| --- | --- |
| `GET /feedback` | 服务运行的平台 → `{ system, arch }` |
| `POST /feedback/preview` | `FeedbackDraft` → `{ title, body }`，由本机校验并生成 Markdown |
| `POST /feedback` | `{ draft: FeedbackDraft, login }` → `{ url }`。核对仍在使用预览确认的账号，向本项目的固定仓库提交 |

`FeedbackDraft` 的 `kind` 为 `bug`、`feature`、`docs` 或 `other`，提供 `title` 和 `fields`。问题还需要 `impact`。可选的 `environment` 只有 `version`、`build`、`interface` 和 `language`。校验出错用 `bad_request`，详情给字段名和校验原因。Issue 关闭时用 `github_refused`，详情为 `issues_disabled`。送达未知时用 `github_failed`，详情为 `unconfirmed`；先查 Issue 列表，再决定是否重试。

## Skills

`project` 为空时表示所有项目。

| 方法与路径 | 内容 |
| --- | --- |
| `GET /skills?project` | `{ agents, skills, problems }` |
| `GET /skills/{id}?project` | `{ text, files }` |
| `PUT /skill-states?project` | `{ agent, skill, enabled }` → 新的列表 |
| `GET /skill-market?q` | 搜索 skills.sh，至少两个字符 |
| `GET /skill-market/detail?id` | 说明、全部文件、扫描结论、`hash` |
| `POST /skill-market/install?project` | `{ id, hash, agents }`；内容有变化时返回 `skill_changed` |
| `GET /skill-pack?project` | 内置的通用技能包：`{ name, version, description, files, user, project }`。`user` 和 `project` 是智能体会读的文件夹，各带 `linked`（是不是指向程序那一份的链接）和 `state`：`missing`、`current`、`older`、`newer`、`edited` |
| `PUT /skill-pack?project` | `{ folders, replace? }` 放上链接 → `{ kept }`；不能建立链接时放副本。没有 `project` 就是用于所有项目。改过的要写 `replace: true`，否则返回 `skill_exists`；原来的内容另存，`kept` 是位置 |
| `POST /skill-pack/remove?project` | `{ folders }` → `{ kept }` |
| `POST /skill-pack/check?project` | 打开项目时调用：更新没改过的旧内容，返回 `{ ask, updated, version }`。`ask` 表示该询问用户 |

## 智能体

| 方法与路径 | 内容 |
| --- | --- |
| `GET /projects/{id}/task-models?provider=…&task=…` | `{ sources, last, revision }`。两个参数都可省略。`sources` 仅列 `set_up` 的非订阅提供商，另保留主项目上次选择和 `task` 指定任务的来源及型号。删除配置或暂时不可用时带 `reason`。全新安装返回 `sources: []`。服务内的 `revision` 变化时重新读取清单和试用结果。只改默认模型会刷新清单，原型号的试用结果仍有效，自动重试和续接沿用原型号。按来源给名称、执行程序、是否本机（`this_computer`）、本地地址（`local`）、付费方式、可用性和原因、权限及模型。各模型附试用结果和上下文，未知长度先按 32,768。省略 `provider` 只列已知型号，不探测本机或联网。指定 `provider` 才向该来源查“问 AI”的清单和模型运行位置。未核实的本地地址可返回 `payer: unknown`。查询失败看 `list_error`。上次选的按主项目记，订阅为 `null` |
| `POST /projects/{id}/task-models/preview` | `{ route, permission, task? }`。续接时传任务编号核对原绑定。返回 `route`、执行程序 `agent`、来源名 `name`、`permission`、`payer`（`metered` 按量、`local` 免费、`unknown` 未知）、`trial`、`will_try`、上下文、`warnings`（`small_context`、`tries_tools`）和试用、派发、重选或续接时必须回传的 `seen_route`。只查元数据。试用可能有少量费用 |
| `GET`、`POST /projects/{id}/tasks` | 任务列表，最近的在前。每项都有 `route`、`provider_name`、`payer`、`result`，没有值时为 `null`；`bill` 在没有账单时省略。派新任务时传 `{ agent, permission, tree, push, text }`。`permission` 为 `plan`、`manual`、`auto` 或 `full`。`tree: true` 使用独立工作树。启动失败时，若独立工作树相对初始快照有文件改动，返回 `file_changed`，保留工作树和失败记录，用户可撤回或接着做。可带 `check: { command, rounds }`，指定做完后运行的命令和失败时最多再改几次。`model` 是 `{ model, effort }`，`null` 时依次用项目、全局的 `agent_models` 和智能体自己的默认；这时在 `seen_model` 里带上给用户看过的那个，和现在的不同就返回 `agent_model_changed`，`details` 里是现在的。带 `card` 时，看板上那张卡片算这个任务在做。还没有允许智能体时返回 `agent_consent_needed`，`details` 里是它的名称；项目只允许本地模型时拒绝订阅任务 |
| 带 `route` 的任务 | 试用、派发、重选、续接都必须传 `seen_route`，绑定项目、提供商、协议、地址、模型、密钥、项目许可、档位、计费与是否试用。缺失或不符返回 `relay_choice_changed`，重新预演。单独试用成功后也要重新预演。`route: { provider, model }` 覆盖 `agent` 和订阅模型设置。Anthropic 限 Claude 型号，由 Claude Code 执行。其余由 Codex 执行，排除订阅 `chatgpt`。没有试过或上次不会用工具就先试，失败不派。自动档可在任务目录改文件，超出权限问用户。仅本机项目不能完全访问。清单和详情带 `route`、`provider_name`、`payer` 和同一份已累计的 `bill`。任务详情里未设置的 `route`、`provider_name`、`payer`、`result` 和 `bill` 都省略。其中 `requests` 是生成请求数，`incomplete` 表示缺少用量，`cost` 是总费用（十亿分之一美元），本地为 0，未知为 `null`。查清单不扫描账本或按当前价格重算。连接失败或明确被拒的请求只记总账。可写任务没有成功完成工具操作（不含提问）时 `result` 为 `nothing_done`，不能采用 |
| `GET`、`DELETE /projects/{id}/tasks/{task}` | 一个任务和它的全部过程，运行时每秒读一次；从列表删除已结束的 |
| 任务详情里的命令 | 可选的 `command_displays` 和 `command_outputs` 都以 `steps` 的零基序号作键。前者的值为 `{ shell, launcher, script }`，覆盖能逐字核对的 Codex 执行项和批准请求，缺失时显示原来的 `about`。后者的值为 `{ text, stderr? }`，每条保留遮盖密钥后的最后 4000 个字符，最多 32 条。`stderr: true` 表示命令成功且来源独立报告了错误输出，目前两家任务协议只提供合并输出。两张表为空时各自省略 |
| `POST …/{task}/say`、`POST …/{task}/stop` | 传 `{ text, seen_route? }` 接着说。停止无需请求体，成功返回 204。API 和本地任务续接必须传回预演的 `seen_route`。启动时为 `working` 且 `starting: true`，此时停止或启动失败恢复上轮状态。每轮核对原提供商、地址、密钥和项目许可。有变化先重选。只有订阅任务派活与续做碰到保留线返回 `agent_reserve_reached`（40507），`details` 为重置时刻。进行中到线会在轮末进入 `stopped`，最后一个 `problem` 用同一错误码，`detail` 为重置时刻 |
| `PUT …/{task}/model` | `{ model, effort }`：订阅接下来用的模型和档位，`null` 由智能体决定。对话已经开始时，会换成它默认的名称再记下；不知道是哪个就返回 `agent_default_unknown`。API 和本地任务改传 `{ route, seen_route }`，重选会检查工具能力并开始全新会话。两种任务不能互换。正在运行时返回 `task_running` |
| `GET /agents/{agent}/models?project&refresh` | 智能体有哪些模型和档位，`own` 是它自己的默认，`effort` 是它设置里的档位，对没写档位的每个模型都算数；不清楚的是 `null`。会启动它一下，不向模型发送内容；问不到时 `models` 为空，`error` 是原因，不记住。带 `project` 时，项目要已经允许智能体，否则返回 `agent_consent_needed` |
| `POST …/{task}/answer` | `{ request, allow }`，回答过程里 `allowed` 为 `null` 的请求。没等到回答任务就结束的，`allowed` 是 `false`，`unanswered` 是 `true` |
| `GET …/{task}/changes`、`GET …/{task}/diff?now&path&old_path` | 和开始时相比改了什么。`diff` 的 `now` 取自 `changes`，这样列表和差异说的是同一时刻 |
| `GET …/{task}/repositories` | 任务自己的文件夹里别的 Git 仓库，不含被忽略的。它们进不了分支，也不在备份里 |
| `GET …/{task}/submodules` | 任务自己的文件夹里，子模块有哪些内容别处没有：`[{ path, commits, files, backups, ignored, more_ignored, state }]`，也就是没推送的提交、没提交的文件、备份和忽略的文件。`state` 是看到的状态，同意丢掉时原样带回。没有就是空的 |
| `GET …/{task}/ignored` | 任务自己的文件夹里被 Git 忽略的文件：`{ paths, total, state }`，`paths` 是前 20 个。它们不进提交，也不在备份里。不含链接，也不含名称表明能重新生成的文件夹，例如 `node_modules`、`target` |
| `POST …/{task}/accept`、`POST …/{task}/discard` | 采用时可传 `message` 和 `accepted`，分别是为工作树提交的说明和已经接受的密钥提示。撤回原地任务时按主项目占位，有其他原地写任务时返回 `task_running`。采用或撤回碰到外部锁时返回 `tree_locked`，详情给出 Git 记录的原因和解锁命令。工作树目录已删除也检查子模块记录。撤回清理中断后可重试，已删除的工作树、分支和快照引用会跳过。文件夹里有别的仓库时两个都返回 `task_holds_repositories`，什么都不改，`details` 里是文件夹的名称。子模块里有别处没有的内容时返回 `task_holds_submodules`。撤回可以在 `repositories` 和 `submodules` 里带上用户同意丢掉的，多出来的仍然拒绝。采用只能带上 `submodules` 里只剩忽略的文件的那些。有被忽略的文件时，两个都要在 `ignored` 里带上看过的 `state`，没带或者又多出来就返回 `task_holds_ignored` |
| `GET`、`POST /projects/{id}/batches` | 一次写的几件，最近的在前；写下新的一组，什么也不开始。传 `{ title, request, permission, push, at_once, items }`，`permission` 只能是 `manual` 或 `auto`，最多 8 件。每件的 `id` 由页面给，`after` 用它指先后，绕圈返回 `batch_circle`。回答里每件有 `item`（原文，用来编辑）、`shown`（给人看的，需求全文在 `request_shown`）、`standing`（怎样了）、`model`、`task`、`commit`；`behind` 是因为会改同样的文件而排出的先后。`standing.state` 的意思见设计文档 5.149 |
| `PUT /projects/{id}/batches/{batch}` | `{ version, batch }`，整组换掉。`version` 不是最新的返回 `file_changed`。已经有任务的件，除了位置和 `after` 都不能变，否则返回 `batch_item_begun`。`check.seen` 不接受页面传的值 |
| `POST /projects/{id}/batches/{batch}/start` | `{ version, item?, seen? }`。省略 `item` 就照先后全部开始；带上就马上开始这一件，不等别的。`seen` 是用户看到的：`[{ item, check?, model?, route? }]`，`check` 原样传回 `shown.check`，建议的命令没带就返回 `batch_check_unseen`；`model` 同任务的 `seen_model`；`route` 是预演给的 `seen_route`，用 API 和本地模型时必须传。原因是 `batch_start_unknown` 的那件可能已经有任务，省略 `item` 时会跳过它。某一件不能开始时，请求照样成功，原因在它的 `standing.why` 里 |
| `POST /projects/{id}/batches/{batch}/stop` | 停掉在做的，不开新的，采用过的不动。返回整组。写不进文件时也先停，再报错 |
| `DELETE /projects/{id}/batches/{batch}?version` | 只删清单，任务都留着；正在开始的那件会停下 |
| `GET /plans?refresh`、`PUT /plans/{agent}` | 订阅还剩多少；什么时候提醒、给自己留多少。`refresh` 必须传布尔值。加上 `cached=true` 时只看已有读数，不启动智能体，优先于 `refresh`。`agent` 是 `claude`、`codex` 或 `antigravity`（共用 `Program`）。Antigravity 读取 `agy usage --json`（不调用会打印邮箱的 `agy login --status`），组名放在 `scope`，`used` 往多用的方向取整，`kind` 是它自己写的套餐名（例如 `Google AI Pro`），在后台另查，第一次会晚几秒；没有 `credits`；退出码 1 或全都看不懂时返回 `agent_failed` 并留着旧读数，没装 `agy` 时 `installed` 为 `false`。`keep_session` 和 `keep_week` 是 5 小时和每周额度留给用户的百分比（0 到 90，默认 10 和 5，存在 `plans.more.json`），`PUT` 只传改了的字段。`kind` 是订阅的种类；`with_chatgpt` 表示它和登录的 ChatGPT 是同一个账号，额度也是同一份。`windows[].pace` 说撑不撑得到重置：`mood` 是哪一档，`readings` 是这一期的读数，`at_reset` 是重置时约百分之几，`runs_out_at` 是几点用完；看不出来时 `why` 写原因。`runs_out_at` 已过又没有新读数时，下一次请求会多读一次，同一期只有一次。读不全时 `error` 是 `agent_failed`，`windows` 留着上次的。`credits` 是套餐用完后付费的：Codex 给个数 `left`，Claude Code 给最小货币单位的 `spent` 和 `cap`；没有或不清楚时是 `null` |
| 同上，保留额度 | Claude Code 和 Codex 的 `stop_at_reserve` 默认开启，`false` 只提醒。Antigravity 的拦截状态始终为 `false`。`hold_connected` 表示外部终端钩子已接上。`reserve` 为 `null` 或当前最早重置的一项 `{ minutes, keep, left, resets_at, expires_at, seen }`，`expires_at` 为读数失效时间。只认已登录订阅、不经自定义网关、不限模型的 5 小时或每周读数，且读数不足 10 分钟、尚未重置。`allowed_until` 是放行截止时刻或 `null`。时间均为 RFC 3339。单独 PUT `{ seen_reset: resets_at }` 表示看过，加 `allow_until_reset: true` 则允许这一家用到重置。过期的决定返回 `git_outdated_view`。PUT `{ allow_until_reset: false }` 收回许可。确认或收回本期放行时，单独发送请求，避开 `watched`、`threshold`、`keep_session`、`keep_week` |
| `POST /agents/tries` | 传 `{ provider, model, seen_route }`，原样回传项目预演凭证。在联系提供商前核对。凭证缺失或地址、模型、密钥有变时返回 `relay_choice_changed`，请重新预演。用随机短词试一次 `echo` 调用和结果回填。最多两次模型请求，每次最多输出 128 个 token，按测试记账，可能收费。不带项目内容。返回 `{ result, reason?, context: { tokens, known }, warnings }`，问不到时 `reason` 是服务错误码。`result` 为 `yes`（会）、`no`（不会）、`unavailable`（现在问不到）或 `unsupported`（协议还不支持）。另按顺序向该地址查询 Ollama、LM Studio 和兼容 OpenAI 的模型信息。查不到上下文长度时 `tokens` 用 32,768，`known` 为假。低于 16,384 时 `warnings` 为 `["small_context"]`，否则为空数组。除 `unavailable` 外按提供商、地址、协议、模型和密钥编号在内存里记 24 小时。试用等待期间撤销项目许可或改变所用连接会中断请求，两次发送前都复查。所用密钥、地址或模型清单变化时清掉旧结果。`no` 可以重新预演、确认费用后再试一次。试用后重新预演。结果不授予项目许可。 |
| `GET /agents/tools`、`PUT`、`DELETE /agents/{agent}/tools` | 用户自己的智能体（`claude`、`codex`、`antigravity`）装了没有（`installed`）、有没有接上本程序的工具；接上；断开。`waits` 是它等用户回答的秒数，`is_hasty` 表示时限太短、可以延长。Antigravity 不启动 `agy`，只改 `~/.gemini/config/mcp_config.json` 中 `mcpServers.owo-git-agent` 一条（`timeoutSeconds: 1800`）；读不懂返回 `skill_settings_unreadable`，不写文件 |
| `PUT /agents/{agent}/tools/limit` | 让智能体等到用户回答：在它的设置里，只给我们自己的那一条写明时限（Claude Code 和 Codex 写完读不出来时恢复原样，Antigravity 设为 `timeoutSeconds: 1800`） |
| `GET /agents/hooks` | 跟随外部智能体（设计文档 5.104）：`{ agents, projects, holds, held }`。每个智能体有 `state`（`off`、`on`、`outdated`）、`silenced`（用户关掉了全部钩子）和 `file`。`projects` 是正在跟随的项目。`holds` 和 `held` 是拦 Git 的那个钩子和要先问的项目（5.126）。只读文件，马上回答 |
| `GET /agents/hooks/setup` | 接上之前要给用户看的，每个智能体一项：上面那几样，再加 `installed`、`version`、`oldest`（最旧能用的版本）、`entries`（会往 `file` 里写什么，一字不差）、`obstacle`（不能接上的错误名）和 `hold`（另一个钩子的 `state` 和 `entries`）。要启动两个智能体问版本，可能要等一会儿；答案留一分钟 |
| `PUT /agents/{agent}/hook` | `{ on }`：把钩子写进它的设置，或者去掉。版本太旧返回 `20995_hook_agent_too_old`，读不懂的文件不写，写的时候一直被别人改就返回 `30207_file_changed` |
| `PUT /projects/{id}/follow` | `{ on }`：跟随这个项目里的智能体，或者停止。`id` 是工作树时，算它的项目 |
| `GET /agents/news?after` | 哪些项目里的智能体刚走了一步：`{ number, projects }`。带上上次的 `number` 时，有新的才回答，最长等 25 秒。只说哪里有动静，不说是什么 |
| `GET /agents/lamps` | 每个有动静的项目返回 `{ project, light, agent, id, doing, since, others, back_at, also? }`。灯按 `waits`、`works`、`limit` 的顺序取首个匹配状态；`others` 是同状态的其他工位数。`since` 和 `back_at` 用 Unix 秒，额度恢复时间未知或灯不为 `limit` 时 `back_at` 为 `null`。`also` 列出同项目其余等回答或在工作的工位，字段为 `light`、`agent`、`id`、`doing`、`since`，空时省略。安静的项目不在里面 |
| `POST /agents/steps` | 只给钩子用，只认 `ear.json` 里的那把钥匙，界面的令牌不行。收到的只用来显示 |
| `PUT /agents/{agent}/hold` | `{ on }`：另一个钩子，会改东西的 Git 命令先等用户（设计文档 5.126）。规则和 `/hook` 一样，写的内容是 `hold.entries` |
| `PUT /projects/{id}/hold` | `{ on }`：在这个项目里先问用户，或者不再问。`id` 是工作树时，算它的项目 |
| `GET /agents/holds` | Git 钥匙只返回 `{ proof }`，核对成功才在原连接交出命令。用 `reserve-gate.json` 里各家独立的钥匙询问额度时（启动另一家时用被启动方的钥匙）返回 `{ proof, reason? }`，只有仍须拦截才带 `reason`，不发送命令，不能用这把钥匙 POST |
| `POST /agents/holds` | 只给那个钩子用，只认 `gate.json` 里的钥匙。用户决定以后才回答，最长 10 分钟；断开就不等了。`verdict` 是 `go`（整行都给用户看过）、`partly`（同意了，但有一部分看不到，智能体照自己的规则再问）、`no`（附给智能体的 `reason`）或 `free`（没有要问的项目）；`proof` 和上面一样。本程序正在关闭时回答 `no`。这里不运行任何命令 |
| `GET /agents/missed` | 没问就运行了的：本程序没开着的时候由钩子记下，不知道在哪个文件夹运行的由本程序记下。只有时间、智能体、项目和操作的种类，没有命令。`project` 是 `null` 表示不知道在哪里；`full` 表示列表满了，后面还有没记下的 |
| `POST /agents/missed/seen` | `{ until }`：用户看过了到这一刻为止的，用最新一条的 `seconds`。之后来的留着 |
| `GET`、`PUT /agents/visits` | 用户自己开的智能体用过哪些工具，最近的在前，只在内存里；`PUT` 用 `{ paused?, shown? }` 暂停它们、关掉提示，重启后仍然有效。`name` 是智能体自己报的，没有核实过；`refused` 是拒绝它的错误名；申请 Git 操作的另有 `operation` 和 `ended`；`ended` 是 `unsaved` 时，用户同意了但备份没有做成，所以没有运行，`why` 写原因。`stopped` 是不能再申请的 |
| `POST /agents/visits/allow` | `{ project, name? }`：让这个智能体在这个项目里再申请。未报告名称的智能体用 `null` 或省略 `name` |
| `GET /agents/sharing` | 仅页面令牌。返回 `{ all, projects, active }`。全局默认 `all` 为 `first`，项目编号到档位的映射 `projects` 优先。档位有 `first`（首次询问）、`each`（每次询问）、`ask`（可以互看互问）和旧许可 `read`（可以互看，首次提问仍询问）。`active` 是有临时许可、申请或正在进行的对话访问的项目编号数组 |
| `POST /agents/sharing` | 仅页面令牌。传 `{ level, project? }`，返回更新后的完整状态。`level` 必填，可取 `first`、`each`、`ask`。指定项目时还可用 `null` 恢复跟随全局。省略 `project` 只改全局。降档会取消受影响的临时许可、等待和正在问的副本 |
| `GET /agents/asks?project=<id>` | 仅页面令牌。返回 `{ asks, left_this_hour }`。记录按开始时间倒序，最多 100 条，保留 30 天。每条为 `{ id, asker: { connection, name, agent }, agent, talk, title, question, talk_tokens, answer, state, error, tokens, payer, cost, started_at, ended_at }`。`asker` 给出连接编号、自报的名称和据此辨认的类别（`claude`、`codex` 或 `antigravity`）。后两项未知时为 `null`。`agent` 和 `talk` 是被问的智能体和对话编号。状态取 `running`、`done`、`stopped` 或 `failed`。`talk_tokens` 保留提问时的重读估算，旧记录没有此项时返回 `null`。回答、错误名、用量、费用和结束时间没有时为 `null`。`tokens` 含 `input`、`cached`、`cache_write`、`output`，费用单位为十亿分之一美元。`left_this_hour` 是过去一小时内还可启动的次数 |
| `POST /agents/asks/{id}/stop` | 仅页面令牌。停止这个问题及其进程，丢弃回答。成功返回 204，已结束返回 `request_over` |
| `DELETE /agents/asks?project=<id>` | 仅页面令牌。清空本项目已结束的提问，保留正在问的、用量账本和过去一小时内的启动次数。成功返回 204 |
| `GET /agents/requests?after` | 返回 `{ version, reads, requests }`。`reads` 是读许可清单，读代码每项目最多一项，互看申请另带 `talk: { agent, id, title }`（标题未知时为空串）、当前档位 `level`、是否包括上一级 `above` 和能否长期放行 `lasting`。提问另带 `ask: { question, payer, talk_tokens }`。问题已遮密钥，付款方式为 `subscription`、`metered` 或 `unknown`，`talk_tokens` 与下文 `context_tokens` 的算法相同，查不到时为 `null`。各项都包含申请编号 `id`、项目编号 `project`、项目名 `project_name`、未经核实的智能体名字 `agents`（未报名字为 `null`）和截止时间 `ends`。`requests` 是已展示的 Git 申请，附预演。`working` 表示已经批准、正在执行。`held` 表示是钩子拦下的，同意后由智能体自己运行，`command` 是整行；`others` 表示这一行还会启动别的程序，`lost` 表示有一部分在哪个文件夹运行要到运行时才知道，`unseen` 是预演里没有的后续命令。没能预演时 `trouble` 写原因。同一行还会改动别的项目或工作树时，它们在 `also` 里，各有自己的预演；回答一次算全部。可把上次的 `version` 作为 `after` 传回。有变化或最多等 25 秒后回答 |
| `POST /agents/reads/{id}` | 只接受页面登录令牌和仍在等待的申请编号。`{ decision }` 对读代码取 `allow` 或 `local_only`，保存项目的 `ai_policy`。对互看和提问，`once` 仅限本连接、请求方、项目及目标对话。提问只放行这一句，`each` 下互看也只放行本次。只有 `lasting: true` 时才接受 `project`。互看时立即把本项目设为 `ask`。提问时先接受本次决定，等副本确认订阅付费和保留额度后才保存。按量或付款方式未知的提问只能逐次批准。所有申请都能用 `no` 拒绝，选项不适用时返回 `bad_request`。成功返回 204，申请已结束返回 `request_over`。不批准 Git 命令 |
| `POST /agents/requests/{id}` | `{ decision, round, reason? }`，`decision` 是 `agree`、`no` 或 `never`（钩子拦下的不能用）。`round` 是看到的那一次；内容已经换了得到 `git_outdated_view`，智能体已经不等了得到 `request_over`，另一个窗口先同意了得到 `request_agreed`。回答后马上返回，结局看 `/agents/visits` |
| `POST /mcp` | 给智能体的工具，每次收一条 JSON-RPC 消息。带 `id` 时返回 JSON-RPC 回答，无 `id` 的通知完成后返回 202。只读工具有 `project_status`、`preview_integration`、`conflicts`、`board`、`ci_runs`、`ci_log`、`commits`、`show_commit`、`line_history`、`disk_usage`、`quotas`、`talks`、`talk`。另有可能花费额度的 `ask_talk`。外部智能体另有 `request_git`，任务运行时由程序使用 `approve` 请求许可。谁在调用写在 `params._meta`：`io.modelcontextprotocol/clientInfo` 和 `owo-git-agent/connection`，由 `owo-git-agent mcp` 填写。`quotas` 每家带 `stops_tasks`、`stops_terminal`（到线时会拦哪两处）和 `allowed_until`（临时放行到何时，平时为 `null`）。外部智能体在任何文件夹里都能用 `quotas`，其余工具只在列表里的项目允许云端模型后回答。`ask` 时同项目共用一次询问，按等待者中最早的截止时间结束，最后一个调用断开就撤回。除下文的 `ask_talk` 外，一次调用的全部询问共用一个截止时间，比工具时限早 10 秒，最短 1 秒、最长 600 秒，未读到时限时，认出的 Claude Code 等 600 秒，Antigravity 等 170 秒，Codex 和未识别的调用方等 50 秒。拒绝本次或超时返回 `isError`，提示到设置改许可，同名智能体在该项目一小时内不再弹窗。`local_only` 直接拒绝。暂停时用工具一律得到 `isError` 和原因。`request_git` 还要在剩余时间内确认命令；断开连接就收回申请 |
| `POST /git-wishes` | 智能体想改动 Git，传 `{ args, folder, input, editor }`，只接受本轮的 Git 专用令牌。先用派生标识请求 `GET /agents/holds`，验证证明后在同一本机连接提交。回答附 `proof`，替身必须核对。最多等 100 秒，回答 `go`、`no` 或 `wait`；`wait` 时用同样的内容再问一次。`go` 带 `checked`，表示是否已经查过密钥；`no` 带 `reason` |

`board` 工具返回精简文本（不超过 6,000 个 Unicode 字符，经密钥遮盖，不含 `is_covered` 藏起来的卡片）。可选参数为 `stage`（`doing`、`review`、`planned`、`idea`、`done`、`archived`、`dropped` 或 `open`）、`offset`（非负整数，翻页用）、`card`（单张卡片编号，返回完整说明和全部未完成步骤，不能与 `stage`/`offset` 同用）、`numbering`（上次返回的看板编号）。不带参数时按 `doing`、`review`、`planned`、`idea` 顺序，栏内沿用用户排的顺序，每张一行（不含空字段和说明）；放不下时末尾写明各栏剩余数量和下一页 `offset`。参数错误或编号因标记改动对不上时返回 `isError` 说明并提示重读，不返回空看板。

三个对话工具的成功回答首行标明引用，`talks` 和 `talk` 的次行为 JSON。只限同项目，包括工作树和归档对话，排除子模块和垃圾桶。桥接程序按启动目录确定项目，程序直接派出的任务使用自己的项目。仅当用户明确勾选加入上一级的对话时，才包括直接在上一级打开的对话，不含兄弟目录。

按真实路径确认项目及工作目录的归属。上一级已属于另一个项目时不能借用。从上一级调用时，优先使用该目录自身已列出的项目。否则只考虑勾选了它的项目，没有就返回 `unknown_project`，只有一个就使用它。若有多个，三个工具都可传 `project` 指定名称或编号。未指定或无法选定时返回 `which_project`，只列符合条件的项目名。这个参数不能跨项目访问。

服务先检查暂停、项目归属、仅本地、全局来源许可和读代码许可。未开启请求的来源（列表为两个来源都没开）返回 `talk_read_off`，不询问。

- `talks` 没有必填参数。返回 `{ talks: [{ id, agent, title, status, updated_at, context_tokens }], more }`，按最后活动倒序最多 50 项，`more` 为剩余数。状态取工位状态或 `archived`，时间无法确认时 `updated_at` 为 `null`。`context_tokens` 用最近一次请求的输入估算重读量，含缓存读写，扣除重复计算的部分，不含输出。只用已读到的数字。压缩后只看新请求。没有读数时返回 `null`。只列已开启的来源，不另问互看。
- `talk` 传 `{ agent, id, before?, project? }`，来源为 `claude` 或 `codex`。互看许可和读代码许可共用本次调用的截止时间。对该项目或连接已经放行时直接读取，程序直接派出的任务读自身对话也无需再次批准。拒绝返回 `talk_consent_needed`，超时返回 `request_over`，同项目同名请求方一小时内不再弹窗。放行前不返回对话是否存在。返回 `{ messages: [{ role, text }], before }`，角色为 `user` 或 `agent`。最近 10 轮按时间正序，每页总长最多 16,000 字节。长消息可分段，翻页时原样传回整数 `before`，为 `null` 时到头。桥接程序用 `notifications/owo/connected` 保持连接，断开时清除临时许可。
- `ask_talk` 传 `{ agent, id, question, project? }`。问题长 1 到 4,000 个字符。建议先用 `talk` 看最近几轮，记录里没有答案才问，一次把问题说全。服务不强制先读。Claude Code 和 Codex 可以在不保存的副本上回答。Antigravity 只能提问。每问一句，副本都要重读整段对话，使用被问方的额度。发出问题前，副本会核对隔离设置、账号和额度。只有核实订阅付费后，才保存本次提问选的项目许可并放行符合条件的等待请求。密钥先遮住，回答标出不可见字符，最多 16,000 字节，截断时写明。等许可和回答共用 590 秒，最后 180 秒留给回答。断开、收回许可或用户停止都会结束进程。
- 取得许可并核实归属后才检查忙碌状态。每个对话同时最多问一句，全程序最多两句（`ask_busy`）。每项目过去一小时最多启动 10 次（`ask_too_many` 附下次可问的时刻）。明确未启动会退回次数，已发送但未确认的保留次数。提问记录损坏或超过 4 MiB 时保留原文件，该项目一小时内返回 `ask_too_many`。保留额度到线返回 `ask_quota_kept` 并点名被问方。订阅账号或计费条件变化时返回 `ask_denied`，需重新确认。未获许可、超时、停止分别为 `ask_denied`、`ask_too_slow`、`ask_stopped`。任务不能问自己（`ask_itself`），副本不能调用本程序（`ask_nested`）。尝试用工具或请求许可返回 `ask_used_tool`，原目录丢失返回 `ask_folder`，版本不认识所需隔离设置返回 `ask_version`，无法安全取得回答返回 `ask_failed`。都不交出部分回答。

`GET /usage` 加上 `agents=true` 时统计任务和互相提问，否则统计模型。在别处进行的对话两边都不算，见 `GET /usage/talks`。

## 看板（前缀 `/projects/{id}/board`）

一张卡片的 `stage` 是 `idea`、`planned`、`doing`、`review`、`done`、`archived` 或 `dropped`。`news` 为真表示归档以后又有动静；`finished` 是 `[{ title, note? }]`，只有做完的旧事合成的卡片才不为空。

`GET /talk-sources` 列出这台电脑上每个 agent 的对话文件夹和文件个数，不读内容。`app` 是桌面版记着“归档了哪些”的文件夹，和 Claude 的对话一起读取；别的 agent 为 `null`。允许读取哪些由设置里的 `read_claude`、`read_codex` 决定；都为 `null` 时 `/scan` 不读取任何对话，只读项目里的计划文件。

除 `/lookup`、`/mentions`、`/talks`、`/archive`、`/work`、`/timeline`、`/desks`、名为 `preview` 的、`/lines/…`、`/tasks`、`/files/commit` 和 `/trash/delete` 外都返回整个看板：`{ cards, scanned_at, talks, overview, above, files, order, trash, trash_news, returned, away, numbering, moved, kept_in }`，卡片按 `order.rule` 排好。

`labels` 里的感叹号保留，例如 `!!api`；`weight` 是卡片的重要程度，0 到 3。`own_weight` 是用户自己设的，为 `null` 时按标记算。`advice` 是模型建议现在做它的理由。`order` 是 `{ rule, mine, suggested_at }`，`rule` 是 `weight`、`mine`、`suggested`、`recent` 或 `first`，`mine` 是用户自己的顺序（卡片编号）。

`trash` 是分拣出去的对话：`[{ agent, talk, title, opening, cause, newer?, at, bytes, files, alone }]`。`cause` 是 `limit`、`login`、`failed`、`interrupted`、`command`、`unanswered`、`copy`（内容在新的一份里都有）、`resent`（回答在新的一份里都有，最后一句没有得到回答，改写后重发了）或 `moved`（用户自己移过来的）；只有 `copy` 和 `resent` 带 `newer`，它是取代这个对话的编号。`alone` 为真表示取代它的那份已经永久删除，这是剩下的一份，这时没有 `newer`。`files` 是它的每一个文件，最早的在前：`[{ talk, bytes }]`。`trash_news` 是用户还没听说过的：`{ talks, bytes }`，说过以后用 `PUT /trash/told` 清掉。`returned` 是用户移到垃圾桶、又有人接着用、因此回到看板的，格式和卡片的 `sources` 相同，也用 `PUT /trash/told` 清掉。

一个对话可以有好几个文件：在 Claude Code 里接着说，有时会另开一个，把前面的抄过去。它只算一个对话，编号是最新那个文件的；用旧文件的编号来问也找得到它。卡片的 `fork` 是从它抄了开头、后来各走各路的另一个对话 `{ agent, talk, title, at, quote }`，没有就是 `null`。

`workers` 是谁在做这张卡片，最近的在前：`[{ agent, talk, task, title, model, at, claimed }]`。`claimed` 为真表示是指定的，可以取消；`task` 是本程序里的任务；`talk` 在智能体开始之前为 `null`；`model` 读不到时为 `null`。

`/work` 里的 `actors` 是对话和它们的子代理：`{ agent, id, title, model, folder, branch, parent, presence, began_at, active_at, going, doing, end, beside, totals, outcome }`。子代理的 `id` 是 `对话编号:自己的编号`。`presence` 是 `busy`、`idle`、`recent`（一小时内有动静，别的不知道）或 `quiet`。`parent` 是 `{ actor, how }`，`how` 是 `helper`（记录里写着）、`instructions`（两边有同一段说明）或 `copy`。`totals` 是 `{ files, commits, steps, spent, cost, unpriced }`，`steps` 是 `[做完的, 全部]`，`cost` 的单位是十亿分之一美元；读不到的是 `null`，不是 0。`end` 是子代理的结果，对话是 `null`。`beside` 是后台命令和子代理的个数：`{ running, done, failed, stopped, unclear }`，`unclear` 是有开始、不知道怎么结束的。

`outcome` 是最后一轮做得怎样：`{ state, doing, waits }`，还在做时是 `null`。它和 `/desks` 里这个工位最后一段的 `state`、`doing` 始终相同（设计文档 5.129）：`done` 做完了；`halted` 停下了，`doing.kind` 写着为什么，`asked { text }`（最后问了一句，但不是问用户，或已经没人能回答）、`left { steps }`（还差几步）、`unfinished`（标题上的标记说还没完）或 `stopped`（被停下）；`your_turn` 等用户回答或允许，最后一行问了用户时 `doing` 也是 `asked`；`failed` 失败了，`doing` 是 `broke { why, what }`；`unclear` 记录里看不出来。`waits` 为真表示用户现在有事要做，页面用橙色；对话关了或超过一天没有动静就是假的，字照样在。

`acts` 里每条是一件事：`{ id, actor, from, to, kind, …, end, spent }`。`kind` 和它带的内容：`asked { by }`、`answered { model }`、`edited { folder, path }`、`ran { note, background }`、`committed { commit, branch }`、`started { title, whom }`、`told { whom }`、`called { server, tool }`、`loaded { skill }`、`planned { done, all }`、`other { name }`。`end` 是 `running`、`done`、`failed`、`stopped` 或 `unclear`（有开始，不知道怎么结束的）。命令只有智能体自己写的说明，没有原文。`spent` 只有回答才有：`{ input, output, cache_read, cache_short, cache_long, estimated }`，`cache_short` 和 `cache_long` 是存 5 分钟和 1 小时的缓存写入。

`away` 是只在别的分支上的卡片，包括写进文件的任务和你改过的行：`[{ branch, path, count }]`，它们现在不在 `cards` 里。`kept_in` 是本程序保存看板的文件。

**点名一张卡片时带上 `X-Board-Numbering`**：文件里一行的卡片，编号会随标记变，旧编号还可能到了文字相同的另一行。所以看板有一个数 `numbering`，只在有卡片换了编号时加一；每张卡片也带着它。凡是写了卡片编号的请求（`/cards/{card}…`、`/order`，以及带 `card` 的 `POST /projects/{id}/tasks`），请求头都带上看到这个编号时的数。

- 后来又换过一次编号：程序认得出，照样改到用户看到的那一张。
- 换过不止一次，或者说不准是哪一行：返回 `file_changed`，什么也不改。重新读取看板后再决定。
- 不带请求头：编号按现在的算；同样文字的行不止一行时返回 `file_changed`。

**写进项目文件的请求不用卡片编号**，而是带上用户看到的那一行。每张来自文件的卡片有 `line`：`{ path, file, line, text, alone }`，`file` 是整个文件的指纹，`text` 是那一行的原文，`alone` 表示当时文件里没有别的行写着同样的字（不看方框和标记）；计划的是它的大标题，没有地方可写的是 `null`。请求原样带回去：

- 文件没变：就是那一行。
- 文件变了：原文还在，并且那时和现在都只有这一行写着这些字，才算是它。
- 其他情况返回 `file_changed`，什么也不写。重新读取看板后再决定。

从卡片开始任务时（带 `card` 的 `POST /projects/{id}/tasks`）说不准是哪一张，任务不会开始，返回 `file_changed`；卡片已经不在时照样开始。

`moved` 是最近一次换编号的对照，从旧编号到新编号，`null` 表示说不准。不是文件里一行的卡片，编号不变，不受这些限制；`/names` 只管来自对话的卡片，所以不用带。例外只有一种：旧看板里同一个对话有几张卡片，合成一张时，去掉的编号在 `moved` 里指向留下的那张。

| 方法与路径 | 内容 |
| --- | --- |
| `GET` | 保存的看板，不读取对话 |
| `POST /scan` | `{ above?, files? }`，读取对话和计划文件并更新。`files` 是 `{ 路径: 是否读取 }`，只改写到的那几个。`above` 决定以后是否包括上级文件夹，不写或为 `null` 时沿用上次的选择 |
| `GET /lookup?text` | 相似的卡片和以前的提问，最多 5 条，最像的在前 |
| `POST /cards` | `{ title, note, stage }`，自己记一张 |
| `PUT /cards/{card}` | `{ title, note, stage, unsorted? }`，修改或移动。`stage` 为 `dropped` 表示放弃。`unsorted` 为真时放回“待分类”，只限来自文件的卡片。做完的旧事合成的卡片只能是 `done` 或 `archived`。放不了时返回 `bad_request` |
| `DELETE /cards/{card}` | 只能删除自己记的；其他卡片返回 `bad_request`，请改为放弃 |
| `POST /cards/{card}/restore` | 撤销最近一次删除，标签、重要程度、位置和认领都还在。服务重启后就不能撤销，返回 `unknown_card` |
| `PUT /lines/tick` | `{ line, ticked }`，勾上或取消那一行的方框，只改那一个字符。返回 `{ board, line }`，`line` 是写完以后的那一行，撤销时带上它 |
| `POST /lines/labels/preview` | `{ line, labels }` → `{ line, new }`：写进文件会改什么。`line` 是那一行现在的样子，确认以后带上它 |
| `PUT /lines/labels` | `{ line, labels }`，把标签写进那一行，返回同 `/lines/tick`。计划文件改的是大标题 |
| `PUT /cards/{card}/labels` | `{ labels }`，换掉全部标签，最多四个有效。只记在看板里，重新读取后还在 |
| `PUT /cards/{card}/weight` | `{ weight? }`，0 到 3，传 `null` 或省略时按标记算 |
| `PUT /cards/{card}/claim` | `{ agent, talk?, task?, claimed }`，把卡片指定给一个对话或任务，或者取消。带 `task` 时以它为准。对话不在上次读取的里面时返回 `unknown_talk`；来自对话的卡片和旧事合成的卡片返回 `bad_request` |
| `PUT /cards/{card}/place` | `{ stage, unsorted?, before?, after? }`，放进一栏，并排在另一张卡片的上面或下面。带 `before` 或 `after` 时，看板从此按用户的顺序显示 |
| `PUT /order` | `{ rule, mine? }`，选排序规则；带 `mine` 时换掉用户自己的顺序 |
| `POST /names/preview` | `{ cards, language }` → `{ provider, model, local, plan, cards, characters, cost }`：让模型起标题会发送什么、大约多少钱，不发送任何内容。`cost` 为 `null` 表示价格未知 |
| `PUT /names` | `{ names: [{ card, title, note }] }`，换掉卡片的标题和说明，用于采用模型的建议和撤销 |
| `POST /tasks/preview` | `{ path?, stage, title?, cards?, merge? }` → `{ places, path, branch, line, under, lines, seen, same, pending, hinder }`：把新任务（`title`）或自己记的卡片（`cards`）写进待办文件会加哪几行，不写任何内容。省略 `path` 或传 `null` 时取第一个能写的文件。`same` 是文件里已经有的，`pending` 是文件里原有的、没提交的改动，`hinder` 是不能提交的原因：`operation`、`detached`、`ignored` 或 `null` |
| `POST /tasks` | 传预览确认的 `path` 和 `seen`（那时文件的指纹）及要写入的内容，返回 `{ board, path, branch, cards }`。没带 `seen` 或文件变了时返回 `file_changed`。`path` 必须是预览里 `places` 的一个。`merge` 是同意合并的卡片；文件里已经有同一件事而没同意时返回 `task_known`，超过看板能逐条读取的数量时返回 `list_full`，文件都不变 |
| `POST /files/commit` | `{ path, message, accepted? }` → `{ id }`：只提交这一个待办或计划文件，不推送。支持 `X-Rehearsed`。不在任何分支上时返回 `git_detached` |
| `PUT /trash` | `{ talks, back }`，把垃圾桶里的对话放回看板。程序收走的以后不再自动收走，用户自己移过去的和没有移过一样；`back` 为假时重新按规则判断 |
| `PUT /trash/told` | `{ talks }`，用户已经知道这些对话进了垃圾桶，或者从那里回来了，不再放进 `trash_news` 和 `returned`。别的都不改 |
| `POST /trash/move` | `{ talks }`，把对话移到垃圾桶。文件不动，用 `PUT /trash` 放回。几个里有一个不行就都不移：`30870_talk_running`（开着，或一小时内有动静）、`30871_talk_archived`、`30872_talk_of_task` |
| `GET /archive` | 归档的对话，最近的在前：`[{ agent, talk, title, opening, at, by }]`，`by` 是 `app`（在 Claude 桌面版里归档）或 `user`（在这里归档） |
| `PUT /archive` | `{ talks, archived }`，归档或取出，返回新的列表。只记在本程序的数据里，桌面版不变 |
| `POST /trash/preview` | `{ talks }`，删除这些对话会怎样，什么都不改：`[{ talk, bytes, pieces, refused, protection?, files_stay, beginning_of }]`。有 `protection` 时表示不能移入垃圾桶的原因，可以是 `open`、`recent`、`unknown`、`archived` 或 `task`。`pieces` 是文件个数：一个对话的几个文件一起删，有一个不能删就都留下。`refused` 是不能删的原因：`running`（还开着，或一小时内有动静）、`wanted`（不在垃圾桶里）、`changed`、`elsewhere`（别的项目里也有这个对话的文件）、`failed`，可以删时为 `null`。删除以后还可能是 `partly`（删掉了一部分文件，剩下的删不掉，还在）和 `gone`（早就被别人删掉了）。`beginning_of` 是会丢掉开头的对话，格式和卡片的 `sources` 相同：它们从这里分出去，只抄了最后几条，以前的别处没有。`bytes` 包括附带的文件；`files_stay` 为真表示它们被别的对话引用，会留下 |
| `POST /trash/delete` | `{ talks: [{ talk, bytes, beginning_of? }] }`，**永久删除**对话文件，返回 `{ board, talks }`，`talks` 的结构同上。`bytes` 必须是预览里的数，`beginning_of` 是预览里写明的那些对话的编号；和现在的对不上、或者少了一个，就不删 |
| `GET /mentions?words` | 对话里同时出现这些词的卡片：`[{ card, quote }]`。每行一个词，最多 12 个、共 400 字节。只读允许读取的对话，不发给模型 |
| `DELETE /summary` | 撤销模型的归纳和它建议的顺序 |
| `GET /talks` | 上次读取时这个项目有哪些对话，最近的在前：`[{ agent, talk, title, model?, at }]`。不重新读取 |
| `GET /talks/{agent}/{talk}?before&limit` | 一个对话的消息 `{ title, updated_at, messages, first, total }`，从最后往前。有几个文件时连着给，抄过去的部分只出现一次；从新文件开始的那条消息带 `new_file: true`。只能读和这个项目有关的对话。Claude Code 子代理的 `talk` 是 `对话编号:自己的编号`，Codex 子代理用自己的线程编号，均与 `/work` 一致 |
| `POST /talks/{agent}/{talk}/open` | 在 Claude 应用里打开，仅限 `claude` |
| `GET /work?lately` | 谁在这个项目里做过事，最近的在前：`{ actors, bonds, week, older, trashed, archived }`。`week` 是最近 7 天开始的后台命令每一类用了多久，格式和下面的 `took` 相同，几个对话同时跑的也只算一次。`bonds` 是两个对话之间推出来的关系，撞车的在前：`[{ between, clash, files, apart, branch, cards }]`，`files` 是在同一个文件夹里都改过的，`apart` 是各在自己的工作树里改的，`cards` 是卡片编号。`lately` 是 `now`（一小时内有动静的）、`week`（默认，最近 7 天）或 `all`；`older` 是没列出来的更早的个数；`trashed` 是垃圾桶里的个数；`archived` 是归档的个数，它们不在 `actors` 里，也不算进 `older`。只读允许读取的对话 |
| `GET /work/{agent}/{actor}?since&limit` | 其中一个做了什么：`{ actor, goal, steps, files, commits, jobs, took, jobs_unsaid, acts, total }`。`files` 是 `[{ path, elsewhere }]`，在别的工作树里改的，`elsewhere` 写着那个文件夹，否则是 `null`；`commits` 是 `[{ id, subject }]`，`subject` 是提交说明的第一行。`jobs` 是后台命令，在跑的在前，其余最近的在前，最多 200 条：`[{ id, note, category, waits, command, from, to, end, seconds }]`，`command` 已经遮住密钥；`took` 是每一类有几条、用了多少秒：`[{ category, count, running, seconds, added, waits, unclear }]`，`seconds` 把同时跑的只算一次，`added` 是各条相加；`jobs_unsaid` 是 `true` 表示可能还有：旧版 Codex（0.162 以前）没有写每条命令是不是在后台。`acts` 按时间排，只给最近的 `limit` 条（默认 500，最多 5000），`total` 是全部条数。带 `since` 时只要那之后发生或结束的，以及还在跑的 |
| `GET /timeline?lately` | 每个对话什么时候在工作，最近的在前：`{ rows: [{ agent, id, title, going, busy, clashes }] }`。`busy` 是 `[{ from, to }]`，停 10 分钟以内的算连着；`clashes` 是其中和别的对话撞车的部分：`[{ agent, id, times }]`。`lately` 同上 |
| `GET /desks?since` | 从 `since` 起谁在做什么：`{ project, desks, events, needs, followed }`，时间都是 1970 年以来的秒数。每个工位有 `spells`（`[{ from, to, state, doing, step, steps }]`，首尾相接，`to` 为 `null` 表示还在继续）和 `items`（后台每一项）。`events` 是往来：`handed_out`、`told`、`returned`、`asked`、`broke`、`merged`、`cut_off`。`needs` 是要用户处理的，等得最久的在前。除了等回答的问题和最后一句问话，没有原文。接续过的对话只有一个工位，编号是最新一份记录的，`before` 是以前几份的编号。`live` 表示这个工位现在的状态来自钩子，`followed` 表示正在跟随这个项目，`project` 是它的编号，打开的是工作树时也是，`GET /agents/news` 用的就是它 |
| `POST /desks/{agent}/{actor}/answered` | `{ since }`：用户已经在智能体自己的终端里回答了。只改显示，不告诉智能体。返回 `{ answered }`，它已经不在等时是 `false` |
| `GET /desks/{agent}/{actor}?since` | 其中一个的原文：`{ task, said, letters, commits, jobs_unsaid }`。`jobs_unsaid` 和上面的相同。`actor` 也可以是 `before` 里的编号。`letters` 按 `events` 的编号放着往来的话。每段最多 300 个字，密钥已遮住。没有允许读取时返回 `unknown_talk` |

## 模型

| 方法与路径 | 内容 |
| --- | --- |
| `GET /providers` | 列表；只返回密钥存放位置，不返回密钥。已保存的自定义名称也会返回。非订阅提供商保存了密钥、地址或型号，选为默认值，或本次启动以来读到过 Ollama、LM Studio 的模型清单时，`set_up` 为真。只有内置值、环境变量或空记录时为假。`ready` 表示具备发起问答的条件。`key_unread` 为真表示系统的密钥环没回答，不知道有没有密钥：这时 `ready` 为假，也不会改用别的密钥 |
| `PUT /providers/{id}` | `{ name, base_url, model, key }`；`key` 替换正在使用的密钥，为 `null` 时不变。`name` 只有 `custom` 能有，最多 40 个字符，为空时用原来的名称，不写时不变 |
| `POST /providers/{id}/keys` | `{ alias, key }`，再存一个密钥；别名最多 40 个字符，可以为空 |
| `PUT /providers/{id}/keys/{key}` | `{ alias, key?, used }`，`key` 为 `null` 或省略时保留密钥，`used` 为 `true` 时改用它。`environment` 是环境变量里的，只能选用 |
| `DELETE /providers/{id}/keys/{key}` | 删除密钥，正在使用时改用下一个 |
| `GET /providers/{id}/models` | 账号可用的模型名 |
| `POST /providers/{id}/test` | 发一次很短的真实请求 → `{ answer }` |
| `GET /quotas?refresh` | 每个云端服务商的剩余额度。`reported` 为 `true` 表示来自服务商，否则按本机用量估算。金额是该币种的十亿分之一；`refresh=true` 时立即重新查询 |
| `PUT /providers/{id}/quota` | `{ key, currency, watched, start?, threshold?, restart }`。`key` 和 `currency` 指明是哪一份，`start`、`threshold` 为 `null` 或省略时用默认值，`restart` 表示从现在重新计算 |
| `GET /usage?days&offset&zone` | 最近 `days` 天（含今天，1 到 400）的用量，按天、模型、项目和功能汇总。`zone` 是用户的时区名，如 `Europe/Berlin`，每一天都按那天的时差开始和结束。`offset` 是用户的时钟现在比 UTC 快多少分钟，必须有；没有 `zone` 或者认不出它时，每一天都用这个数。金额是十亿分之一美元；`unpriced` 是没算进金额的请求数。每个模型还有 `time`（总用时，毫秒）、`timed`（其中几次记了用时）和 `speed`（每秒写多少 token），没有记录时 `time` 和 `speed` 为 `null`；智能体的还有 `paid`：`plan`（订阅）、`key`（API 密钥），分不清时为 `null`。`failures` 是失败的请求：提供商、模型、错误码、次数；连不上或被拒绝的不在任何合计里 |
| `GET /usage/day?day&offset&zone&agents` | 某一天（如 `2026-12-24`）返回 `{ usage, credit }`。`usage` 同上，`credit` 记录那天每个密钥、每个币种的额度开始和结束时各是多少，用掉和充值多少。`reported` 为假时是按本机用量估算的。没有记录就没有这一项 |
| `GET /usage/talks?offset&zone` 加 `days` 或 `day` | 本程序以外的对话用了多少，见设计文档 5.118。`days` 和 `day` 只能带一个，意思同上。`agents` 是允许读取谁的对话，没有许可的不在里面。`reading` 不为 `null` 时后台还在读，数字会增加，过一会儿再问；`all` 是有新内容的记录数，还不知道时是 0。`failed` 是没能完整读取的智能体，它的数字缺了或者不对，下次请求会再试；`unread` 是读不出来、没有算进来的记录数。按天、模型、项目和程序（`terminal`、`desktop`、`editor`、`script`、`unknown`）汇总，token 多的在前；项目编号为空的是其他文件夹。`cost` 是按 API 价格折算的，没有人付过，不要和上面两个接口的相加 |
| `GET /projects/{id}/tokens?offset&zone` | 一个项目从头到尾用了多少 token，见设计文档 5.127。把外面的对话和账本里属于这个项目的加在一起，任务和子代理都算，同一条回答只算一次。`total`、`months`、`models`、`spenders`（`claude`、`codex`、`own` 即本程序自己）和 `talks`（用得最多的十个对话）的结构相同：`tokens` 是四种分开的数，互不包含；`untold` 是没有报出 token 的请求数；`would` 是走 API 约多少（十亿分之一美元），转发任务按账本里的实际费用算。`unpriced` 是费用未知的请求数。转发任务的 `models` 行带实际 `provider`，按提供商分别统计，执行方 `by` 是 `codex`。这些都是查得到的，所以是“至少”。`agents`、`reading`、`failed`、`unread` 同上。`earlier` 是第一份记录（`before`）以前、用户自己有提交的天数和估算，不在任何一个合计里；`guess` 为 `null` 表示能比的太少，未知。对话的 `title` 为 `null` 表示项目的对话里没有它，多半是记录已经删掉，`open` 为假时打不开 |
| `PUT /usage/price` | `{ provider, model, price? }`：自己的价格，每个 token 十亿分之一美元。`price` 为 `null` 或省略时恢复官方价格 |

## 重的活排队

排队不靠这些接口，它们只看和调整顺序。没有“运行一条命令”的接口（ADR-0051）。

| 方法与路径 | 内容 |
| --- | --- |
| `GET /queue` | `{ paused, places, entries }`。`entries` 先是正在跑的，再按开始的先后列出等着的；`state` 是 `running`、`gave_way`（跑满两小时，别的不再等它）、`ending`（已取消，正在结束）、`waiting` 或 `lacks_space`（等磁盘空间）。时间都是秒数，不是时刻；说不准时 `starts_in` 为 `null`；`overdue` 表示等满两小时，所以排在同样重要的前面 |
| `PUT /queue` | `{ paused, places }`：暂停后，正在跑的继续，新的不开始；`places` 是最多同时跑几个，1 到 8 |
| `POST /queue/{number}/jump` | 插到所有等着的前面，重要程度变成 `asked`（点名要的）。命令行不能设这一级 |
| `POST /queue/{number}/cancel` | 取消；正在跑的由排队的那个程序自己结束 |

已经不在队伍里时返回 `20950_queue_gone`。

## 正在传的

获取、拉取和推送要等到做完才回答。中途进行到哪了，另外来问；只读内存，可以每 0.5 秒问一次。

| 方法与路径 | 内容 |
| --- | --- |
| `GET /transfers` | 正在进行的，和最近 1 分钟内结束的，先开始的在前。自动获取不在里面。只放在内存里 |
| `POST /transfers/{number}/stop` | 结束 Git 和它启动的全部程序。只是提出要求，结果由原来那个请求回答。`can_stop` 为 false 时返回 `transfer_settled`，例如子模块正在更新，或 Wiki 已经进入安装阶段 |

每一条的字段（时间都是秒数，不是时刻）：

| 字段 | 含义 |
| --- | --- |
| `project`、`kind`、`rehearsal` | 哪个项目（也可能是它的另一个工作目录）。`kind` 是 `fetch`、`pull`、`push`、`publish`（新建仓库后的推送）、`tag`（推送标签）、`wiki`（首次下载）或 `submodule`（更新）。`rehearsal` 表示还在预演，顺利结束就从列表里消失 |
| `step` | `waiting`（等同一个远程上的另一个操作）、`rehearsing`、`checking`（查密钥）、`saving`（备份）、`connecting`、`hook`（项目里有推送前的检查时，连接和检查都算这一步，因为从外面分不出来）、`packing`（整理）、`uploading`、`downloading`、`server`（都传完了，服务器在处理）、`finishing`（都收到了，在本机收尾）、`files`（更新文件）、`asking`（中断后问服务器收到没有） |
| `done`、`total` | 这一步的对象个数，Git 没说时为 `null` |
| `bytes`、`speed` | 已传多少字节、每秒多少。`bytes` 在传完后留着 |
| `load` | 只有推送有：最多要传多少字节、几个提交、几个文件、最大的是哪个。是估算的上限；3 秒算不完就是 `null` |
| `remote` | 远程的名称、是不是 GitHub、第几个、共几个 |
| `item` | 只在更新子模块时出现，`number` 是当前子模块的序号（从 1 开始），`count` 是这一批的总数 |
| `running`、`silent` | 已经多久；多久没有动静。满 10 分钟没有动静就停止（自动获取总共最多 2 分钟） |
| `can_stop`、`stopping` | 现在能不能停；已经要求停止，正在结束 |
| `end` | 结束后才有 `outcome`、`ago`、`error`、`detail`、`bytes`、`updated`。`bytes` 只算出事的那一项，没传就是 `null`。`updated` 计已成功的远程、标签批次或子模块。批量更新子模块时，这里记录第一条错误，原接口仍返回逐项结果 |

`outcome` 有五种：`done`；`arrived`（中断了，但服务器已经收到，原来的请求算成功）；`stopped`（`transfer_stopped`）；`failed`；`unknown`（`push_unconfirmed`：中断了，问不出收到没有）。

## 和模型的对话（前缀 `/projects/{id}/chats`）

| 方法与路径 | 内容 |
| --- | --- |
| `GET` | `[{ id, title, updated_at, archived, messages, context? }]`，最近的在前 |
| `GET /{chat}` | 一个对话和全部消息；旧版本保存的回答没有 `source` |
| `PUT /{chat}` | `{ title, archived }` |
| `DELETE /{chat}` | 永久删除 |

会话详情、列表项、改名结果和新回答里的 `chat` 都可能带 `context`。它有 `provider`、`model`、`total`、`messages`、`omitted` 和 `breakdown`。后者有 `looked_up`、`conversation`、`base`、`other`，相加等于最后一次模型请求的总数。和计费用的 `source` 分开计算。没有有效读数就省略。

`GET /projects/{id}/chat-context-limit?provider=…&model=…` 返回 `{ limit, source }`。来源是 `provider`、`user` 或 `unknown`，未知时 `limit` 为 `null`。同一路径的 `PUT` 接收 `{ provider, model, limit }`，填写 1 到 4 294 967 295 的整数，或用 `null` 清除，返回实际采用的上限。

## AI 功能（前缀 `/projects/{id}/assist`）

| 路径（均为 POST） | 请求 | 结果 |
| --- | --- | --- |
| `/commit-message` | `{ language }` | 字符串 |
| `/integration` | `{ source, language }` | 字符串 |
| `/conflict` | `{ path, language }` | `{ summary, checks, blocks }`，不写文件 |
| `/chat` | `{ chat?, text, language }` | `{ chat, text, source, used, reasons? }`。`used` 是查过和做过什么。不写 `chat` 时开始新对话；有回答后才保存。`source` 是回答的模型、用量和费用。用哪个模型由项目的 `chat_model` 决定，为 `null` 时用默认模型 |
| `/rewrite` | `{ path, before, text, after, wish }` | `{ text, diff }`，不写文件。三段文字合起来是编辑器里的内容，只有 `text` 会变 |
| `/board` | `{ language }` | 整个看板。先重新读取对话；没有对话时返回 `no_conversations` |
| `/names` | `{ cards, language }`，来自对话的卡片，最多 40 张 | 建议的标题和说明：`[{ card, title, note }]`。不改看板，同意后用 `PUT /board/names` 换掉 |

回答是 `application/x-ndjson`，每行一个 JSON：

```
{"type":"thinking"}
{"type":"text","text":"…"}
{"type":"done","result":…}
```

`/chat` 先报告实际使用的模型是否留在本机或内网（`local`），再报告它在做什么。经本机转到云端的也算云端。

```
{"type":"model","local":true}
{"type":"tool","used":{"tool":"read_file","about":"src/main.rs","server":null,"outcome":"running"}}
{"type":"tool_ended","outcome":"done"}
{"type":"context","context":null}
{"type":"asks","id":"…","question":{"kind":"git","operation":"commit","command":"git commit …","rehearsal":{…}}}
{"type":"changed"}
```

读到文件时，`tool_ended.about` 给出实际路径和指定的行号，替换 `tool.used.about`。失败或拒绝时，事件可带 `error`、最多 5 个候选路径 `choices` 和脱敏后的 MCP 错误文字 `detail`（最多 300 个字符）。程序拦截 Git 命令为 `failed`，用户不同意为 `refused`。

回答和重新打开的消息中，`reasons` 与 `used` 按下标对应，每项为 `{ error, choices?, detail? }` 或 `null`。没有这组记录时可省略。

每轮模型请求成功结束都会发 `context`，结构同对话的读数，服务商没有用量时为 `null`。流中断或返回错误时，前端恢复到保存值。

`asks` 之后一直等到 `POST /chat-questions/{question}` 收到 `{ consent }`。`{question}` 取事件的 `id`，`consent` 为 `no`、`once` 或 `always`（仅工具可始终放行）。断开连接，问题就作废，再回答会得到 `git_outdated_view`。`changed` 表示项目变了，该重新读取。

## AI 的账号和工具

| 路径 | 说明 |
| --- | --- |
| `GET`、`DELETE /chatgpt` | ChatGPT 账号的状态；退出。`everywhere` 是假时，OpenAI 没有确认会话已结束，本机已经清除 |
| `POST`、`DELETE /chatgpt/sign-in` | 开始登录，返回要在浏览器里打开的 `url`；不等了。登录完成后 `GET /chatgpt` 的 `url` 变回 `null`，失败时有 `error` |
| `GET`、`POST /mcp-servers` | 用户添加的 MCP 服务器；添加一个 |
| `PUT`、`DELETE /mcp-servers/{server}` | 修改，只传改了的部分；移除，先删保存的令牌，正在启动的也一起停下 |
| `POST /mcp-servers/{server}/test` | 重新连接，返回它的工具。来自目录、还没有运行过的，连上以后打开 |
| `DELETE /mcp-servers/{server}/test` | 停下它的程序或连接，正在下载的也停。等着的 `POST` 得到 `mcp_stopped`。列表里 `starting` 为真的就是正在启动 |
| `GET /mcp-market?q` | 搜索 MCP 目录，返回 `{ host, agreed, asked, translated, servers, skipped, missing }`。不带 `q` 时谁也不问，只说有没有市场（`host` 为 `null` 就是没有）、用户同意了没有。`asked` 是实际搜的词：少于三个字符时不搜，为空。中文和德文的常用词换成英文，`translated` 为真 |
| `PUT /mcp-market` | `{ agreed }`：同意去问目录，或收回。没同意时，其他几个都返回 `mcp_market_off` |
| `GET /mcp-market/detail?name` | 一个服务器现在的内容和 `hash`。`ways` 里最多两种用法：本机的命令、网上的地址；都没有时 `refusal` 写明原因 |
| `POST /mcp-market/shown` | `{ hash, way, answers }` → `{ place, with, seen }`：按这些回答会保存什么。`place` 是整条命令或地址，`with` 是一起带上的变量或请求头，人填的内容盖住。不问目录，什么也不保存 |
| `POST /mcp-market/add` | `{ name, hash, seen, way, title, answers }` → 加进列表，关着，不运行。目录里的内容变了，或者会保存的和 `seen` 对应的不一样，都返回 `mcp_market_changed`。没有回答的用默认值，空的回答表示不要 |
| `POST /mcp-market/check` | 查来自目录的服务器有没有新版本，返回列表，结果在 `origin.news`：`newer`、`withdrawn`（撤回了，或者目录里最新的比装着的还旧）、`gone`、`unknown`（这一个没查成）。一个没查成不影响别的，全都没查成才返回错误 |
| `GET`、`POST /mcp-servers/{server}/update` | 目录里的新版本和现在用的 `now`；`{ hash, seen, answers }` → 换成新版本，“以后都允许”的工具重新问 |
| `POST /mcp-servers/{server}/update/shown` | `{ hash, answers }` → `{ place, with, seen, settings, elsewhere }`：换成新版本以后会是什么，还要填哪些。`elsewhere` 是新的服务器名称：地址换了服务器，旧的密钥不带过去，要重新填 |

来自目录的服务器带 `origin`：目录里的名称、版本、有没有运行过、哪些变量或请求头填过。`PUT` 时用 `fields` 单独改其中一项，用 `projects`（项目编号 → 是否放行）放行不许用云端模型的项目。它的命令和地址不能改，返回 `mcp_from_market`；没运行过的不能打开，返回 `mcp_never_ran`。

`PUT` 只传改了的部分，因为窗口里的内容可能是旧的。`forbid` 列出要重新询问的工具；这里不能放行工具，放行只发生在询问的地方。

`secret` 只写不读：接口只说有没有（`has_secret`），系统的密钥环没回答时 `secret_unread` 为真。提供商 `chatgpt` 不能设置地址和密钥。

失败时最后一行是 `{"type":"error","error":{…}}`，里面和普通错误的结构相同，HTTP 状态仍是 200。断开连接会取消请求。项目还没有许可云端模型时返回 `ai_consent_needed`，`details` 里是提供商名称。
