# Git in detail

## Merge and rebase

1. `project_status`: nothing uncommitted that belongs to somebody else, and no unfinished operation.
2. `preview_integration` with the branch to bring in, such as `origin/main`. It tries both ways in a temporary copy.
3. Tell the user the recommendation, the reason, and which files will be in conflict. Wait for the yes.
4. Without the tools: `git merge-tree --write-tree HEAD <branch>` shows conflicts and changes no file.

## Conflicts

- Ask `conflicts` what the sides are. During a rebase, “ours” is the branch you rebase onto and “theirs” is your own
  commit, the other way round than during a merge. Use names (“main”, “your commit”) when you talk about them.
- For each place, find out what both sides wanted. Keep both intentions. Do not take one side of a whole file.
- Afterwards search for conflict marks, and check that no added line of either side disappeared by accident.
  Translations, lists of versions and long tables are where that happens.
- Unsure what somebody meant: show both versions and ask.

## Messages in a task started from the program

| You see | It means | Do |
| --- | --- | --- |
| The command takes long | User is viewing the preview | Wait |
| `The user is still looking at a preview of this command.` | The Git stand-in reached its local waiting limit | Run the exact same command again |
| `fatal: …` with a reason, nothing changed | User refused or Git would fail | Do not repeat. Say what you wanted and ask |
| `OwO! Git Agent does not answer, so nothing was changed.` | Program is closed | Stop and tell the user |
| `This would replace files that Git ignores, …` | Ignored file (e.g. `.env`) would be overwritten | Ask the user to rename or move it first |
| `This would delete files that Git ignores, …` | Same for `git clean -x` or `git worktree remove` | Name only what you created, or ask the user |
| `This would delete work that is in no commit and no backup: …` | Uncommitted work in tree/submodule, or inner repo | Commit your work there first, or ask the user |
| `This names the storage of the project instead of one of its folders, …` | Cannot preview `--git-dir`/`--work-tree` | Run inside the folder without those flags |
| `The sandbox or network policy denied access to the local Git approval service.` | The Git preview could not reach the approval service | Tell the user and ask them to run the same command in an environment that can reach the service and show the preview |
| `OwO! Git Agent stopped this commit. It looks as if there are secrets in it:` | Pre-commit secret check flagged a file/line | Never print the value. Remove it or let the user decide in the program; do not use `--no-verify` |
| `OwO! Git Agent has asked the user, but nobody answered in time.` | The user was not there | Nothing ran. Tell the user what you wanted |
| `Nothing was done. Too many commands wait for the user already.` | Other commands are waiting for the user | Wait for decisions, then retry |
| Push refused with `GH006` or `GH013` | Branch rule, or push protection (secret) on `GH013` | Rule: new branch + PR. Secret: stop, name file. Never bypass |
| Push fails with `push-is-off` in the address | Pushing is off for this task | Leave commits local and say so |

- Do not call Git by full path, alter `PATH`, add aliases or wrap it in scripts to evade previews.
- Run one plain Git command per call; commands inside longer shell lines cannot be previewed cleanly.
- Read-only commands (`status`, `log`, `diff`, `show`) are never held.

## Ask for a Git command with `request_git`

Outside agents only (tasks started from the program do not have it). The user previews and agrees in the program, and the
program runs it. Prefer it for merge, rebase, push, reset and branch deletion.

- Pass the words after `git` in the `args` list, for example `{"args":["merge","--no-ff","topic"]}`. Use supported
  Git commands and options. Common examples include merging a branch and pushing to a configured remote.
- Paths start at your working folder (`.` = all of it). Set `inside` to run elsewhere (`.` = project root, or e.g. `web`).
- Do not modify the project while waiting, or the user must preview again.
- The command approval waits up to 600 seconds, ending 10 seconds before the client timeout when that is shorter.
  Without a configured timeout, the approval waits 50 seconds for Codex or an unnamed client, 170 seconds for
  Antigravity and 600 seconds for Claude Code. The program's connection settings allow 590 seconds for Codex and
  600 seconds for Claude Code and Antigravity. The project-read prompt and command approval share this time. At most
  one command request waits per connection and five in total.
- **One-shot modes:** `codex exec` cancels `request_git` itself (“interactive approval is unavailable”), and `agy -p`
  rejects commands that need approval. Leave Git that changes the history to the user then, and say what you wanted.

| The answer begins with | It means | Do |
| --- | --- | --- |
| `Done. The user agreed.` | Done | Go on; do not run it yourself |
| `The user agreed, but Git could not do it.` | Git’s answer follows the message | Fix the cause, then ask again |
| `The user looked at it and said no.` | Nothing done | Follow their reason, or talk to them first |
| `Nobody answered in time.` | Nothing done; request ended | Say what you wanted; retry only when they return |
| `The user does not want this agent to ask` | Stopped in this project | Do not ask again or do it another way |
| No answer, or connection broke off | May have been done | Check `project_status` first |

Never run a refused command in your terminal either.

## When a Git command of your own is held

When enabled for a project, the hold hook pauses changing Git commands from Claude Code (`Bash`, `PowerShell`, `Monitor`)
and Codex (`Bash`) in your terminal. Run plain Git as usual (words instead of variables/loops; push on its own line).

- It waits up to ten minutes for the user.
- Unaffected by pausing MCP tools; no “never ask again”. Submodules and inner repos have their own switch; work trees
  share the project's.
- If refused or timed out, follow the table above—do not retry via another spelling, script or tool.
- When the service is unreachable, commands can run and be recorded as missed (operation kinds only). If the
  service identifies itself and cannot give a usable decision, the hook stops the operation.

## Push, CI and releases

- Push only when asked. Batch finished work and push once (every push triggers CI).
- Run local checks first; use remote CI for what this machine cannot do.
- CI failed: `ci_runs`, then `ci_log` with the failed job id. Fix the first error, not the last.
- Follow the project's release steps. Without any: date the change log, align versions, push, wait for green CI, then
  tag that commit (sign if the project does). Never reuse a published version.
