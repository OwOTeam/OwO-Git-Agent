# 多个对话同时工作

硬盘、处理器和远程 CI 是大家共用的。一个工作树连同编译缓存会长到 10 GB 以上，两三个就能把硬盘占满。

**先想要不要开新对话**：优先派 subagent；任务复杂、要改很多轮，并且要所有者介入时才开新对话。怎么选、怎么派，见 `owner-profile` 的 `docs/sessions.md`“派活”。写代码的 subagent 和对话一样，要有自己的工作树，也要排队跑测试。

## 开始

| 情况 | 在哪里做 |
| --- | --- |
| 没有别的对话在改代码 | 主文件夹，直接在 `main` 上 |
| 有，而且剩余空间超过 30 GB | 新的工作树：`git worktree add ../.worktrees/owo-git-agent-<主题> -b feature/<主题>` |
| 小改动，而且有闲着的工作树 | 用那一个，换个分支；基础要对得上，没有没提交的改动，也没有测试在用它 |
| 有，但空间不够 | 不新建。写好方案，等前一个对话提交后在同一个工作树里接着做 |
| 只查资料、写方案 | 主文件夹，只读；方案写进 `docs/plans/` |

- 最多两个工作树同时编译。
- 对话标题以 `[WIP]` 开头，做完改成 `[done]`。接着用已经结束的对话时，派活之前先改回 `[WIP]`。
- 工作树里第一次要跑 `npm --prefix web ci`。不要把 `node_modules` 或 `target` 链接到别的工作树：编译会互相等待，清理时会误删。

## 工作当中

- 主文件夹和别人的工作树只读。发现问题告诉那个对话，不替它改。
- 几个对话都会改的文件最容易冲突：`CLAUDE.md`、`docs/DESIGN.md`、`docs/CHANGELOG.md`、三份译文、`openapi.json`、两份 `tokens.css`、错误码。改动集中，不顺手重排。
- **编号会撞**：FR、ADR、设计文档的小节和错误码，合并时以 `main` 上已有的为准，后合并的一方改用下一个空号，并改掉所有引用。
- 端口：安装好的服务占用 7421，测试自己选空闲端口。不要停掉使用者正在运行的服务。
- **每做完一块就提交**。程序一退出，子智能体和后台命令也跟着结束，没提交的只能重做。
- **检查只在没人会切换分支的工作树里跑**。跑到一半换了分支，结果就不算。
- 一个子智能体的对话很长以后，每走一步都很贵。新的一批活交给新的，把要读的文件和要求写清楚。
- 电脑很忙时浏览器测试会超时，加 `--workers 4`。先减少并发重跑，再判断是不是真的失败。
- **省 token 先管住读进来的东西**：`cargo`、浏览器测试和 `git diff` 的输出写进文件，只看失败的行和需要的那一段；`docs/DESIGN.md`、`CLAUDE.md`、译文和 `openapi.json` 很长，先 `grep -n` 再读那几行。`claude-api` 只在改 AI 接入时加载，两套界面的技能只加载要改的那套。为什么，见 `owner-profile` 的 `docs/sessions.md`。

## 交接

完工时告诉负责合并的对话，或写进 `docs/plans/` 里对应的方案：

- 分支和最后一个提交；
- 跑过哪些检查，结果如何；
- 没验证的部分；
- 碰过哪些大家共用的文件，占用了哪些编号。

## 合并和清理

由一个对话负责，按顺序来：

1. 确认每个分支都提交干净、写明了检查结果。别的对话说“做好了”只是报告，要看提交和测试。
2. 先合并别人在等的那个。后合并的先在自己的分支上 `git rebase main`，解决冲突，再快进合并。没有推送过的分支才能这样改写。
   命令前面加上 `python3 scripts/merge_json.py`（例如 `python3 scripts/merge_json.py git rebase main`），接口说明和译文就按键合并，不报假冲突。
3. 冲突逐处看两边各想做什么，不整份选一边。译文、接口文档和样式最容易丢掉一边的内容。
4. 全部合并完，在 `main` 上跑一次 `scripts/check.sh`。
5. 清理：

```bash
python3 scripts/caches.py
```

标着 `merged`、没有 `has changes` 的工作树才能删。先看一眼里面有没有没提交的文件，再逐个执行：

```bash
git worktree remove ../.worktrees/owo-git-agent-<主题>
```

```bash
git branch -d feature/<主题>
```

用 `-d`，不用 `-D`：没合并的分支它会拒绝。对应的对话还没结束时，先问它是否还要用。

## 省硬盘

- 编译的中间结果放在内存里。`/tmp` 是 `tmpfs` 的电脑，在 `~/.cargo/config.toml` 的 `[build]` 里设 `build-dir = "/tmp/cargo-build/{workspace-path-hash}"`：每个工作树各用一份，成品仍在 `target/`，脚本不用改。重启后第一次构建从头开始。`caches.py` 会一起列出和清理。
- **临时构建的产物也放内存。** 验收、复现、试跑不写进工作树，只有要安装、要发布、要留着回滚的成品才放硬盘。先看 `df -h /tmp` 和 `free -h`，做完删掉 `/tmp/owo-build`（`caches.py` 不列它）：

  ```bash
  export CARGO_TARGET_DIR=/tmp/owo-build/target OWO_GIT_AGENT_BIN=/tmp/owo-build/target/debug/owo-git-agent
  ```

  浏览器测试再加 `--output /tmp/owo-build/results`。`node_modules` 留在硬盘，也不要反复删：重装一次要写约 400 MB。
- **不按名字停进程**：`pkill -f turn.py`、`pkill -f vite`、`killall node` 会连别的对话、别的项目一起停掉（2026-12-25 一次停掉了所有人的测试）。只停自己启动的，用编号停，停之前用 `readlink /proc/<编号>/cwd` 看它在哪个文件夹。
- `/tmp` 对每个用户有限额，通常是总容量的 80%，所以 `df` 还显示有空间时就可能写不进去。表现是“Disk quota exceeded”、命令没有输出、测试很快就失败：先清缓存再重跑，不要当成代码的问题。几个对话同时做时，排队跑的编译加 `CARGO_INCREMENTAL=0`，每份缓存少 2 到 3 GB；另建的临时工作树做完就删掉它的缓存。
- 内存里的也有限，几个工作树共用。剩不到 10 GB 时先 `--trim`。
- **两个文件夹不能共用一个编译目录**，工作树、快照和同一个对话的几个分支都算。cargo 只比较文件时间，不看是哪个文件夹，会直接跑另一个文件夹的代码，照样显示通过（2026-12-25 用两个小项目试出来的）。不要用 `CARGO_BUILD_BUILD_DIR` 把它们指到一处，默认设置本来就是一个文件夹一份。
  - 为了省内存非要共用时，拿到锁之后先运行 `find crates web/dist Cargo.toml Cargo.lock -type f -exec touch {} +`，跑完在日志里核对 `Compiling owo-git-domain … (自己的路径)`。看不到这一行，结果就不算。
- 调试版只带行号信息（`Cargo.toml` 的 `[profile.dev]`），出错时仍能看到文件和行号。要用调试器单步执行时，临时设 `CARGO_PROFILE_DEV_DEBUG=full`。
- 每改一次代码，编译器都会留下一份新的测试程序，旧的不会自己消失。每批工作做完运行一次 `python3 scripts/caches.py --trim`，外部库的编译结果会留着，下次不用从头来。
- 分支合并后不再用的工作树，用 `--clean` 或直接删除。
- 安装用的正式版只在主文件夹里编译。
