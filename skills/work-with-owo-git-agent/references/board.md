# The board in detail

## Marks

`[state-area-detail] Title`. The first word that names a state decides the column. The other parts become labels, four
at most, 24 characters each. Capitals do not matter. Never translate the words.

| Column | Words |
| --- | --- |
| Ideas | `idea` `maybe` `someday` `proposal` |
| Planned | `todo` `planned` `plan` `next` `backlog` `queued`, and put off: `paused` `on-hold` `postponed` `deferred` `parked` `later` `undone` |
| In progress | `WIP` `doing` `in-progress` `started` `active` `testing`, and waiting for somebody: `waiting` `blocked` `pending` |
| To review | `review` `need-review` `needs-review` `in-review` |
| Done | `done` `finished` `completed` `shipped` `released` `merged` `deployed` `fixed` `resolved` `closed` |
| Archive, folded up below the columns | `archived` `archive` |
| Given up, a list of its own | `deprecated` `dropped` `abandoned` `cancelled` `canceled` `rejected` `obsolete` `superseded` `duplicate` `wontfix` |

- `[review]` is for work you finished and the user must check. Only the user marks it done.
- Given up beats everything, then archive: `[done-deprecated]` is given up, `[done-archived]` is archived.
- `[backend] Search` names no state: the program judges from the conversation. `[text](address)` is a link, not a mark.
- `!` to `!!!` sets importance (`[!!api] Paging`, `[!!!review] Sign-in`, `[!!!]`). The user owns importance; do not add
  or remove `!` on your own. Keep labels the user wrote back into the file.

## To-do lists: `TODO.md`, `BACKLOG.md`, `TASKS.md`

In the project folder, `doc/` or `docs/` (`.md`, `.markdown`, `.txt`; `TODOS.md` also counts). Every top-level box is a
card.

```markdown
- [ ] [next-api] **Export as a spreadsheet**: customers ask for it every month.
  - [ ] Choose the columns
  - [ ] Test with 100,000 rows
- [ ] [WIP-api] Paging
- [x] Sort by name
```

- Bold part is the title (max 60 chars); the rest is the note (max 400 chars).
- Deeper unticked boxes are open steps (max 160 chars each; ticked ones are skipped). Plans cap listed open steps at 40.
- Without a mark, open = planned and ticked = done. A tick also ends `[WIP]` and `[review]`; only `- [x] [archived]` is
  archived and `- [x] [deprecated]` is given up.
- Two or more boxes already ticked before the board first read the file share one card; later ticks keep their own.
- Over 150 boxes in one file turns it into one card. Move finished items to the change log before that.
- Changing a mark or ticking keeps the card and user edits. Rewording creates a new card and drops them, so do not
  polish entries without a reason.
- Renaming/moving a file keeps its cards if done in one step (`git mv`) with at least half its lines unchanged. Do not
  copy first and delete later: a scan in between makes every card new.

## Plans: `PLAN.md`, `ROADMAP.md`, `docs/plans/*.md`

One card per file with its progress (`PLANS.md`, `doc/` and `.markdown`/`.txt` also count; e.g. `PLAN.zh-CN.md` is
skipped when `PLAN.md` exists). Give each larger feature a heading and checkboxes:

```markdown
# Export as a spreadsheet

Goal, decisions and what is not part of it.

- [x] 1. Columns chosen
- [ ] 2. Export in the background
- [ ] 3. Both languages, documents, tests
```

- `PLAN.md` and `ROADMAP.md` are read at once. Files in `docs/plans/` are chosen once under “Plan files”; tell the user
  when you add one.
- A plan without boxes waits under “To be sorted”.
- The board reads the folder the user manages; another work tree or branch has its own copy.

## What the user sees of your work

The board reads Claude Code and Codex records (plus optional live hooks) to show conversations as a list, map and
timeline; Antigravity records are not read yet. Continued Claude Code files merge into one card and desk.

- **Keep a task list** for multi-step work; the active step shows as what you are doing now.
- **Label background commands** clearly (“Test the engine”, not “Run it”). Never put secrets in a command; masking is
  best-effort and cannot catch every kind.
- **Title subagents and sessions** after their slice of work.
- **Edit files with file tools.** Command-made edits are missing from the list and same-file clash warnings.
- **End turns clearly.** Desks and the Conversations list share one rule for the last turn:
  - Running, queued, or waiting on background jobs/subagents (Codex 0.162+/0.176+; up to 1 h quiet) → working.
  - Clean end, no question or open steps → done.
  - Question in last line, or unanswered question/plan → waits for your answer (turns gray once closed or > 24 h quiet).
  - Unfinished task list → stopped with N steps left.
  - Title `[WIP]`/`[waiting]`/`[paused]`/`[todo]` at rest → stopped, waiting to go on. `[done]` overrides open steps
    and questions (not stopped/failed). `[review]`, `[idea]` and `[backend]` do not decide it.
  - Stopped/interrupted → stopped. Error → failed (red stays). Stopped mid-step → unclear (never guessed).
  - **Subagents:** a subagent's questions and plans go to its parent conversation, not the user. They show as stopped
    (not orange) and do not alert the user or light the project lamp; only permission prompts still alert. Handle
    subagent questions in the parent.
- A board card can be assigned to a conversation, so you need not write your name into it.

## What the board finds in your answers

- Lines starting with `[todo]`, `[next]` or `[idea]`, and lists under headings such as “Not done yet” or “Next steps”.

List only real open work, self-contained (“[todo] Export: test with 100,000 rows”, not “[todo] test it”). Do not repeat
work already on the board, and do not write `[WIP]` or `[done]` to describe other conversations.

The user controls whether conversations are read at all; if off, plan files are the only path to the board.
