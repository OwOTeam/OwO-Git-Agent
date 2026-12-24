# HTTP 接口

供内嵌界面使用，前缀 `/api/v1`。机器可读的完整契约是 [`api/openapi.json`](api/openapi.json)（OpenAPI 3.1，109 个路径、127 个操作），本文只写契约里看不出来的约定。0.x 期间接口可能不兼容地变化。

契约和代码由测试保持一致：`crates/app/tests/contract.rs` 比对路由和错误码，`web/e2e/api.spec.ts` 用真实服务的回答逐个校验结构。

## 约定

- JSON 字段用 `snake_case`。请求里出现不认识的字段会被拒绝。
- 时间一律是 UTC 的 RFC 3339，例如 `2026-12-24T09:30:00Z`。
- 请求体上限 16 MB；上传发布附件除外，它边收边转发。
- 可以带 `X-Request-Id`（8 到 64 个字母、数字或 `-`）；不带就自动生成。回答头、错误和日志里是同一个编号。

## 访问

- 除 `/health` 和 `/session` 外，都需要 `Authorization: Bearer <令牌>`。
- `Host` 必须是 `127.0.0.1`、`localhost` 或 `[::1]` 加端口；有 `Origin` 时也必须是这些地址。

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

全部错误码在 `crates/domain/src/codes/`，编号的含义不再改变。Git 原文到错误码的对应在 `crates/domain/src/failure.rs`。

## 重复请求

`POST` 可以带 `Idempotency-Key`。10 分钟内用同一个键重发同一个请求，会得到第一次的回答，不会再执行一次；同一个键用于不同的请求时返回 `20003_key_reused`。`/assist/` 下的请求不支持：它们不改变仓库，`/assist/board` 重做一次也只是换掉上一次的归纳。

## 分页

`GET /commits` 返回 `{ commits, next_cursor }`。`next_cursor` 为 `null` 表示没有更多；否则原样作为 `cursor` 传回。翻页期间分支有变化时返回 `cursor_expired`，要从头读取，否则会漏掉或重复提交。

## 服务

| 方法与路径 | 内容 |
| --- | --- |
| `GET /health` | `{ app, version }`，无需登录 |
| `POST /session` | `{ code }` → `{ token }`，代码只能用一次 |
| `POST /links` | `{ path? }` → `{ url }`，可顺便添加项目 |
| `POST /quit` | 停止服务 |
| `GET`、`PUT /settings` | 读取、整体保存设置 |

## 项目

| 方法与路径 | 内容 |
| --- | --- |
| `GET /projects` | `{ projects, sublime_merge }` |
| `POST /projects` | `{ paths }` → 逐个结果 `[{ path, repo, error }]` |
| `GET /projects/summaries` | 所有项目的状态摘要 |
| `PUT /projects/{id}` | 修改名称、分组、置顶、AI 许可、wiki 文件夹；`path` 不可改 |
| `DELETE /projects/{id}` | 从列表移除并返回该项；不碰文件夹 |
| `POST /projects/restore` | 放回刚移除的项 |
| `POST /projects/{id}/folder` | 在文件管理器中打开 |
| `POST /discover/folder` | `{ folder }` → `[{ path, added }]` |
| `GET /discover/sublime-merge` | 同上，来自 Sublime Merge |

## 仓库（前缀 `/projects/{id}`）

| 方法与路径 | 内容 |
| --- | --- |
| `GET /status` | 分支、上游、改动、冲突、进行中的操作 |
| `GET /files` | `{ files, truncated }`：Git 跟踪的和没被忽略的文件，最多 50,000 个 |
| `GET /diff?path&staged&untracked` | 一个文件的差异 |
| `GET /content?path&place&commit` | 一个版本的原始字节，类型总是 `application/octet-stream`。`place` 为 `folder`、`staged` 或 `commit`；上限 100 MB，超过返回 `too_large`，没有这个文件返回 `file_missing` |
| `POST /edit` | `{ path, first, old, new }`：把从第 `first` 行起的 `old` 换成 `new`，行内不含换行符。文件里不是 `old` 时返回 `file_changed` |
| `POST /stage`、`POST /unstage` | `{ paths }` |
| `POST /hunk` | `{ path, fingerprint, unstage }`；内容已变时返回 `git_outdated_view` |
| `POST /discard` | `{ tracked, untracked }` → `{ moved_to }` |
| `GET /commits?all&search&path&cursor&limit` | `{ commits, next_cursor }`，每页最多 200 |
| `POST /commits` | `{ message, amend }` → `{ id }` |
| `GET /commits/{commit}` | 详情和文件列表 |
| `GET /commits/{commit}/diff?path&old_path` | 与第一个父提交的差异 |
| `GET`、`POST /branches` | 列表；新建并切换 `{ name, start? }` |
| `POST /branches/switch` | `{ name, remote }` |
| `POST /branches/delete` | `{ name, force }` |
| `POST /fetch`、`POST /pull` | pull 只快进，两边都有新提交时返回 `git_diverged` |
| `POST /push` | `{ mode: "normal" \| "force_with_lease" }` |
| `GET /integrate?source` | 预演 merge 和 rebase |
| `POST /integrate` | `{ source, strategy, autostash }` → `{ result: "done" \| "conflicts" }` |
| `POST /operation` | `{ step: "continue" \| "skip" \| "abort" }` → 同上 |
| `GET /conflicts` | 操作、两侧说明、冲突文件 |
| `GET /conflicts/file?path` | 拆分后的冲突块和 `version` |
| `POST /conflicts/resolve` | `{ path, resolution: { texts, version } }` 或 `{ path, whole: "ours" \| "theirs" \| "delete" \| "as_is" }` |
| `POST /conflicts/reopen` | `{ path }`，恢复冲突重新处理 |
| `GET`、`POST /stashes` | 列表；收起 `{ message }`，包含未跟踪文件 |
| `POST /stashes/{index}/apply` | 取回 → `{ result }` |
| `DELETE /stashes/{index}` | 删除，保留备份 |
| `GET /backups`、`POST /backups/{backup}/restore` | 列表、恢复 |

### 图标、标签和签名（前缀 `/projects/{id}`）

| 方法与路径 | 内容 |
| --- | --- |
| `GET /logo` | `{ candidates, path, undecided, language }` |
| `GET /logo/picture?path` | 项目内的图片，最大 1 MB |
| `GET`、`POST /tags` | 列表；创建 `{ name, target?, message?, sign }`，`sign` 必填 |
| `GET /tags/remote` | 主要远程上的标签 `[{ name, id }]` |
| `POST /tags/sign` | `{ name }`，换成同一提交、同一说明的签名标签 |
| `POST /tags/delete`、`POST /tags/restore` | 删除返回 `{ name, id }`，原样传回即可恢复 |
| `POST /tags/push` | `{ names, allow_unsigned? }`；有未签名的标签时返回 `tag_unsigned` |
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
| `GET`、`POST` | 仓库信息；新建 `{ owner, name, description?, private, ssh? }` → `{ url, pushed, error, detail }`。推送失败不影响仓库已建好 |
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
| `POST /pulls/{number}/merge` | `{ method, commit, delete_branch? }`；`commit` 不再是最后一个提交时返回 `github_outdated` |
| `POST /pulls/{number}/state`、`/ready` | `{ open }`；结束草稿 |

## 签名与 GitHub

| 方法与路径 | 内容 |
| --- | --- |
| `GET`、`PUT /signing?project` | 生效的设置；修改 `{ scope: "all" \| "project", key, sign_commits, sign_tags }` |
| `POST /signing/keys` | `{ name, email, passphrase }` → `{ fingerprint }` |
| `GET /signing/keys/{fingerprint}/public` | `{ public_key }` |
| `GET /github` | 账号、权限、账号里的密钥、进行中的登录 |
| `POST`、`DELETE /github/login` | 开始登录 → `{ code, url }`；取消 |
| `PUT`、`DELETE /github/token` | 检查并保存令牌；删除 |
| `POST /github/keys` | `{ fingerprint }`，把公钥添加到账号 |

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

## 看板（前缀 `/projects/{id}/board`）

除 `/lookup` 外都返回整个看板：`{ cards, scanned_at, talks, overview, above }`，卡片按时间从新到旧。

| 方法与路径 | 内容 |
| --- | --- |
| `GET` | 保存的看板，不读取对话 |
| `POST /scan` | `{ above? }`，读取对话并更新。`above` 决定以后是否包括上级文件夹，不写或为 `null` 时沿用上次的选择 |
| `GET /lookup?text` | 相似的卡片和以前的提问，最多 5 条，最像的在前 |
| `POST /cards` | `{ title, note, stage }`，自己记一张 |
| `PUT /cards/{card}` | 同上，修改或移动。`stage` 为 `dropped` 表示放弃 |
| `DELETE /cards/{card}` | 只能删除自己记的；其他卡片返回 `bad_request`，请改为放弃 |
| `DELETE /summary` | 撤销模型的归纳 |

## 模型

| 方法与路径 | 内容 |
| --- | --- |
| `GET /providers` | 列表；只返回密钥存放位置，不返回密钥 |
| `PUT /providers/{id}` | `{ base_url, model, key }`；`key` 为 `null` 时保留原密钥 |
| `DELETE /providers/{id}/key` | 删除密钥 |
| `GET /providers/{id}/models` | 账号可用的模型名 |
| `POST /providers/{id}/test` | 发一次很短的真实请求 → `{ answer }` |

## AI 功能（前缀 `/projects/{id}/assist`）

| 路径（均为 POST） | 请求 | 结果 |
| --- | --- | --- |
| `/commit-message` | `{ language }` | 字符串 |
| `/integration` | `{ source, language }` | 字符串 |
| `/conflict` | `{ path, language }` | `{ summary, checks, blocks }`，不写文件 |
| `/chat` | `{ messages, language }` | 字符串 |
| `/board` | `{ language }` | 整个看板。先重新读取对话；没有对话时返回 `no_conversations` |

回答是 `application/x-ndjson`，每行一个 JSON：

```
{"type":"thinking"}
{"type":"text","text":"…"}
{"type":"done","result":…}
```

失败时最后一行是 `{"type":"error","error":{…}}`，里面和普通错误的结构相同，HTTP 状态仍是 200。断开连接会取消请求。项目还没有许可云端模型时返回 `ai_consent_needed`，`details` 里是提供商名称。
