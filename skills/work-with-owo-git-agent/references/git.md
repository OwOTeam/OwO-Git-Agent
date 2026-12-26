# Git in detail

## Merge and rebase

1. `project_status`: nothing uncommitted that belongs to somebody else, and no unfinished operation.
2. `preview_integration` with the branch to bring in, such as `origin/main`. It tries both ways without touching a file.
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
| The command takes long | The user looks at the preview | Wait |
| `The user is still looking at a preview of this command.` | The wait was longer than your shell allows | Run exactly the same command again |
| `fatal: …` with a reason, and nothing changed | The user said no, or the command would fail | Do not repeat it. Say what you wanted and ask |
| `OwO! Git Agent does not answer, so nothing was changed.` | The program was closed | Stop and tell the user |
| `This would replace files that Git ignores, …` | A file such as `.env` is only here, and the command would overwrite it | Ask the user to rename or move it. Do not do that yourself |
| `This would delete files that Git ignores, …` | The same for `git clean -x` and `git worktree remove` | Name only what you made yourself, or ask the user |
| `This would delete work that is in no commit and no backup: …` | Changes in the work tree or submodule you want to remove, or another repository in the folder | Commit your own work there first. If it is not yours, ask the user |
| `This names the storage of the project instead of one of its folders, …` | Nobody could see beforehand what the command does | Run it in the folder it is about, without `--git-dir` and `--work-tree` |
| `This has to run outside of the sandbox.` | Nobody can be asked from inside of it | Ask for permission to run the same command outside |
| A push is refused with `GH006`, or with `GH013` | A rule of the branch on GitHub. If `GH013` mentions push protection, it is a secret in a commit instead | For a rule: put the commits on a new branch and suggest a pull request. For a secret: stop and say which file. Never look for a way around either |
| A push fails with `push-is-off` in the address | Pushing is off for this task | Leave the commits local and say so |

- Do not call Git by its full path, change `PATH`, set aliases or write a script to avoid the preview. The user has
  asked to see these steps.
- One plain Git command per call. A command inside a longer shell line has to be confirmed separately, and nobody can
  see in advance what it will do.
- Commands that only look (`status`, `log`, `diff`, `show`) are never held.

## Ask for a Git command with `request_git`

With this tool the user sees a preview in the program, and the program carries the command out. Prefer it for what the
user would want to see first: merge, rebase, push, reset, deleting a branch. Commits they have already allowed can stay
plain Git.

- One command per request, as a list of words without `git`: `["merge", "--no-ff", "topic"]`. No shell, and only common
  commands and options. The answer says why something is not possible.
- Paths begin in the folder you were started in, and `.` means all of that folder. Say `inside` to run it elsewhere:
  `.` for the top of the project, or a folder such as `web`. The user sees which one it is.
- Do not change the project while you wait. If the result would be different, the user has to look again.

| The answer begins with | It means | Do |
| --- | --- | --- |
| `Done. The user agreed.` | It is done | Go on. Do not run the command yourself |
| `The user agreed, but Git could not do it.` | See `git_said` | Repair the cause, then ask again |
| `The user looked at it and said no.` | Nothing was done | Follow the reason they wrote. Without one, talk to them first |
| `Nobody answered in time.` | Nothing was done, and the request is over | Say what you wanted. Ask again only when they are there |
| `The user does not want this agent to ask` | You were stopped in this project | Do not ask again, and do not do it another way |
| No answer, or the connection broke off | It may have been done | Look at `project_status` before anything else |

What was refused here must not be done in your own terminal either.

## When a Git command of your own is held

The user can choose that Git commands which change something wait in your terminal until they have seen a preview. You
do nothing for this: run Git as usual, and give the user up to ten minutes. If the command is blocked, the reason says
whether they said no or nobody answered. Follow it as in the table above, and do not try another spelling, a script or
another tool for the same thing.

Plain commands are easier to preview: words instead of variables and loops, and a push on a line of its own.

## Push, CI and releases

- Push only when the user says so. Collect finished work and push once: every push starts CI.
- Run the checks of the project locally before that. Use remote CI for what this computer cannot do.
- CI failed: `ci_runs`, then `ci_log` with the number of the failed job. Find the first error, not the last.
- Follow the release steps of the project. Without any: date the change log, use the same version everywhere, push, wait
  until CI is green, and only then tag that same commit. Sign tags if the project does. Never reuse a published
  version.
