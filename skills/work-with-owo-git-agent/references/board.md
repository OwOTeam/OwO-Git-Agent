# The board in detail

## Reading the board with the `board` tool

- Without arguments, `board` lists open work in column order: `doing`, `review`, `planned`, `idea`, keeping the user's order inside each column (by default, higher importance first).
- Each card is one line with its `stage`, `id`, importance (`!` to `!!!`), labels, open step count and shortened title. Empty fields and notes are omitted so more cards fit.
- Each response is capped at 6,000 Unicode characters. If cards do not fit, the footer lists how many remain in each column and gives the next `offset` plus the board's `numbering`.
- Optional arguments:
  - `stage`: `doing`, `review`, `planned`, `idea`, `done`, `archived`, `dropped`, or `open`.
  - `offset`: non-negative integer for the next page.
  - `card`: card `id` to read that card's full note and all open steps (cannot be combined with `stage` or `offset`).
  - `numbering`: board numbering from the previous response. Card ids can change when marks in a file are edited; if `numbering` no longer matches (or a card is not found), re-read `board` from the start instead of guessing.
- Covered cards (trashed or merged into another card) are never returned. Invalid arguments return an error message rather than an empty board.

## Marks

`[state-area-detail] Title`. The first word that names a state decides the column. The other parts become labels, four
at most, 24 characters each. Capitals do not matter. Keep state words in English.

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
- `!` to `!!!` sets importance (`[!!api] Paging`, `[!!!review] Sign-in`, `[!!!] Move the files`). The user owns importance; do not add
  or remove `!` on your own. Keep labels the user wrote back into the file.

## To-do lists: `TODO.md`, `BACKLOG.md`, `TASKS.md`

In the project root, `doc/` or `docs/`, these files are picked up automatically. The file extensions are `.md`,
`.markdown` and `.txt`. `TODOS.md` also counts. A list of up to 150 boxes gives one card per top-level box.

```markdown
- [ ] [next-api] **Export as a spreadsheet**: customers ask for it every month.
  - [ ] Choose the columns
  - [ ] Test with 100,000 rows
- [ ] [WIP-api] Paging
- [x] Sort by name
```

- Bold part is the title (max 60 chars); the rest is the note (max 400 chars).
- Deeper unticked boxes are open steps (max 160 chars each; ticked ones are skipped). Plans cap listed open steps at 40.
- An unmarked open box is planned. Ticking it puts it in Done, also when marked `[WIP]` or `[review]`.
  An explicit archive or given-up mark takes precedence on both open and ticked boxes.
- Two or more boxes already ticked before the board first read the file share one card; later ticks keep their own.
- A list with more than 150 top-level boxes becomes one card with steps.
- Changing a mark or ticking keeps the card and user edits. Rewording creates a new card and drops them, so do not
  polish entries without a reason.
- Move or rename a file in one step. The board recognizes a gone file when one new file uniquely matches its
  contents or has enough matching task lines. Keep the task wording while moving it.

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

- `PLAN.md`, `PLANS.md` and `ROADMAP.md` in the root, `doc/` or `docs/` are picked up automatically. Files under
  `docs/plans/` are selected under “Plan files”. Tell the user when you add one.
- An unmarked plan without checkboxes waits under “To be sorted”. A mark on the first heading sets its column.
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
  - A current question or permission request for the user appears even while a background job or subagent is running.
    An unconfirmed question is gray and stays off the list of items that need you.
  - Running, queued, or waiting on background jobs/subagents (Codex 0.162+/0.176+; up to 1 h quiet) → working.
  - Clean end, no question or open steps → done.
  - Unfinished task list → stopped with N steps left.
  - Title `[WIP]`/`[waiting]`/`[paused]`/`[todo]` at rest → stopped, waiting to go on. `[done]` overrides open steps
    and questions (not stopped/failed). `[review]`, `[idea]` and `[backend]` do not decide it.
  - Stopped/interrupted → stopped. Error → failed (red stays). Stopped mid-step → unclear (never guessed).
  - **Subagents:** a subagent's questions and plans go to its parent conversation, not the user. They show as stopped
    (not orange) and do not alert the user or light the project lamp; only permission prompts still alert. Handle
    subagent questions in the parent.
- “Needs you” also includes pending project-read and conversation permissions, Git requests with their operation,
  and reserve notices that still need a decision. A board card can be assigned to a conversation.

## What the board finds in your answers

- Lines starting with `[todo]`, `[next]` or `[idea]`, and lists under headings such as “Not done yet” or “Next steps”.

List only real open work, self-contained (“[todo] Export: test with 100,000 rows”, not “[todo] test it”). Do not repeat
work already on the board, and do not write `[WIP]` or `[done]` to describe other conversations.

The user controls whether to read each supported agent’s conversations. Files and cards added in the app can
continue to appear when conversation reading is off.
