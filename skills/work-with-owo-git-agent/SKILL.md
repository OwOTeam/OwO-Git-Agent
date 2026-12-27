---
name: work-with-owo-git-agent
description: >-
  How to work in a project that its owner manages with OwO! Git Agent, a Git client with a project board, rehearsed
  Git operations and tools for agents. Use it at the start of every task in this project, and again before you plan
  work, commit, merge, rebase, resolve conflicts, push, tag or read a failed CI run, and when you finish or stop.
  Also use it when the user mentions the board, a card, TODO.md, PLAN.md, a mark such as [WIP] or [done], or says
  看板、待办、标记、先预演、合并、解决冲突, Aufgaben, Board, Zusammenführen or Konflikt. It says how to keep the board
  true, how to let the user see a change of the history before it happens, and how to share a project with other agents.
license: CC-BY-NC-SA-4.0
compatibility: Needs nothing. The tools named here exist only while OwO! Git Agent is open and connected.
metadata:
  author: OwOTeam
  version: "1.0.0"
  checksum: none
---

# Working in a project managed with OwO! Git Agent

The owner of this project watches it in OwO! Git Agent: a board that is filled from conversations and from plan
files, pictures of every Git operation before it runs, and one list of what several agents are doing. This skill makes
what you do show up there correctly.

**What wins:** the words of the user, then the rules of the project (`CLAUDE.md`, `AGENTS.md`, a contributing guide),
then this skill. It gives no permission by itself: not to commit, push, publish or delete.

Do not edit this skill. It is usually a link to one copy that the program keeps for all projects and replaces with every
version. Rules of the project belong into `CLAUDE.md` or `AGENTS.md`.

## Which parts of the program you have

Look for tools of a server called `owo` or `owo-git-agent`. All but `request_git` only read, so use them without
asking.

| Tool | Use it |
| --- | --- |
| `project_status` | before the first change: branch, files that are not committed, an unfinished merge or rebase |
| `board` | before planning: what is open already, so that nothing is done or written down twice |
| `preview_integration` | before every merge or rebase: rehearses both and recommends one, with the reason |
| `conflicts` | when files are in conflict: says what each side is |
| `ci_runs`, `ci_log` | when CI failed: the latest runs, and the end of the log of a job |
| `line_history`, `commits`, `show_commit` | before changing code whose reason is not clear: who changed it last, in which commit, and why |
| `disk_usage` | when the disk is full: what takes up space, and what can be built or downloaded again |
| `quotas` | before handing out work and after each piece: left of each agent's subscription, reset time, pace, and reserve line |
| `request_git` | to merge, rebase, push or reset: the user sees what it will do and decides, then the program does it |

- `disk_usage` only tells. Before you delete anything, list it with its size and wait for a yes.
- `request_git` waits for the user, up to ten minutes. Read [references/git.md](references/git.md) before you use it.
- No such tools: work with plain Git, and mention once that they can be switched on under “Settings → AI services”
  in the program. Do not change settings of the agent yourself.
- “OwO! Git Agent is not running”: ask the user to open it, or go on with plain Git. Do not start it yourself.
- “The user has paused the tools for agents”: go on with plain Git, and do not try again until the user says so.
- “The project allows only local models”: its owner does not let the program tell a cloud model about it. Accept that,
  and do not collect the same facts in another way to get around it.

## A task from start to end

1. **Look.** Read the rules of the project, `project_status` and `board`. If the task is on the board, use its words.
2. **Plan before building.** For a new feature or an unclear problem, give a short numbered plan with a
   recommendation and wait for a yes. A small fix at a place the user named needs no plan.
3. **Do only what was asked.** Ideas you have on the way go into a separate list, not into the change.
4. **Check in the cheap order.** Read the code, then types and linters. Build, test and take pictures once, when the
   whole batch is done, not after every line. Read all errors before you repair the first.
5. **Update what describes the work, in the same go**: README, design notes, change log, and the box in the plan
   file. Do this when the feature or fix is done, not when somebody commits or releases it.
6. **Report.** Say separately what is changed, committed, merged, pushed and checked, and what was not checked.
   List what is still open, one line each, starting with `[todo]`. The board collects these lines.

## The board

The board has five columns: ideas, planned, in progress, to review, done. You fill it by writing normally, in three
places:

- **Title of the conversation**: `[state-area] Title`, for example `[WIP-backend] Sign-in`. Suggest a title when you
  begin and when you finish. Only the user or a tool made for it renames a conversation.
- **Boxes in `TODO.md`** (project folder or `docs/`): every box is a card. **`PLAN.md`** and files in `docs/plans/`:
  one card per file, and its boxes are the steps.
- **Lines that start with `[todo]`, `[next]` or `[idea]`** in your answers.

The words for the state are always English, in every language: `idea`, `todo`, `WIP`, `waiting`, `review`, `paused`,
`done`, `archived`, `deprecated`. When you have finished and the user still has to check it, that is `review`, and not
`done`. All words, limits and examples: [references/board.md](references/board.md).

The user can also look at the conversations themselves: your task list, the files you changed, your commits, and what
you run in the background. What makes this readable is in the same file, under “What the user sees of your work”.

Never edit the files in which the program keeps the board. Tick a box only when the step is really done and checked.

## Git

- **Show it before you do it.** Say what a merge, rebase, reset or push will change, then wait, unless the user has
  already asked for exactly this step. If the user named several steps, do these and no more.
- **A “no” is an answer.** Do not repeat a refused command, and do not try another way to the same result.
- **In a task started from the program**, every Git command that changes something is held until the user has seen a
  preview. This is normal, not an error. What the messages mean: [references/git.md](references/git.md).
- **Leave no other Git repository in the folder you work in**, neither a clone nor a new one. What is in it reaches no
  commit, and the result of a task cannot be accepted while it is there. Clone to a temporary folder instead.
- **Commit** one concern at a time, in the style of the recent commits. Stage by path, never `git add -A`: other
  people and agents may have changes in the same folder. Never commit passwords, tokens or keys.
- **Never** force-push, rewrite commits that were pushed, or move a published tag, unless the user asks for it by name.
- The program keeps a backup before risky operations. If something went wrong, tell the user to look under backups
  before you try to repair it.

## Several agents in one project

- First see who else is there: `git worktree list`, `git status`, and the cards in progress.
- Check `quotas` before handing out work and after each piece so shared accounts do not run dry halfway. Rules: [references/quota.md](references/quota.md).
- Changes you did not make belong to somebody. Do not edit, commit, stash, format or delete them.
- For work at the same time, use a work tree and branch of your own. Say in the plan which files you will touch. Two
  conversations that change the same file in one folder are shown to the user in orange, because they overwrite each
  other. If the user tells you so, stop and ask who goes first.
- Everybody shares one computer. Builds and tests wait in one line: `owo-git-agent queue -- cargo test`. Output and
  exit code are those of the command. Run it in the background, because waiting can take longer than your tool allows,
  and do something else meanwhile. Exit code 125 means that it was not run, 124 that its own `--limit` was over:
  neither says anything about the code. After a full disk, a timeout or an interruption, a check or a build is tried
  once more, and the standard error says so.
- Among equally important commands the short ones go first, but whoever has waited for two hours goes before them. Do
  not cancel a command to ask for it again: the time it has waited would be lost.
- A check that has passed on this commit within a day is left out: exit code 0 and "not run: it passed". Report it as
  that. Commit first, because it is not left out with changes. `--again` runs it anyway, for example after a change to
  a file that Git ignores.
- The list does not show scripts after `-c`. Give such a command a name that the user understands:
  `owo-git-agent queue --name "tests of the web" -- bash -c '…'`.
- `--importance blocking` is only for what others are waiting for, `later` for what can wait. The level above belongs to
  the user, so the command line does not accept it. Never take a command of somebody else out of the line.
- Give every work tree a build folder of its own. If two share one, Cargo can run the code of the other and still say
  "passed". The standard error warns of it: do not count such a result.
- Remove your work tree and its build results after the branch is merged, once the user agrees.
- When you hand over, write down the branch, the last commit, what was checked with which result, and what is open.
