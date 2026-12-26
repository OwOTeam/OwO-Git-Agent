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
| `This would delete files that are in no commit and no backup: …` | The same for `git clean -x` and `git worktree remove` | Name only what you made yourself, or ask the user |
| `This reaches the project without being in one of its folders, …` | The command could be neither shown nor backed up | Run it in the folder of the project, without `--git-dir` or `--work-tree` |
| A push fails with `push-is-off` in the address | Pushing is off for this task | Leave the commits local and say so |

- Do not call Git by its full path, change `PATH`, set aliases or write a script to avoid the preview. The user has
  asked to see these steps.
- One plain Git command per call. A command inside a longer shell line has to be confirmed separately, and nobody can
  see in advance what it will do.
- Commands that only look (`status`, `log`, `diff`, `show`) are never held.

## Push, CI and releases

- Push only when the user says so. Collect finished work and push once: every push starts CI.
- Run the checks of the project locally before that. Use remote CI for what this computer cannot do.
- CI failed: `ci_runs`, then `ci_log` with the number of the failed job. Find the first error, not the last.
- Follow the release steps of the project. Without any: date the change log, use the same version everywhere, push, wait
  until CI is green, and only then tag that same commit. Sign tags if the project does. Never reuse a published
  version.
