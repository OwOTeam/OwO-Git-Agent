# The board in detail

## Marks

`[state-area-detail] Title`. The first word that names a state decides the column. The other parts become labels, four
at most, 24 characters each. Capitals do not matter. Never translate the words.

| Column | Words |
| --- | --- |
| Ideas | `idea` `maybe` `someday` `proposal` |
| Planned | `todo` `planned` `plan` `next` `backlog` `queued`, and put off: `paused` `on-hold` `postponed` `deferred` `parked` `later` `undone` |
| In progress | `WIP` `doing` `in-progress` `started` `active` `testing`, and waiting for somebody: `waiting` `blocked` `pending` `review` |
| Done | `done` `finished` `completed` `shipped` `released` `merged` `deployed` `fixed` `resolved` `closed` |
| Given up, a list of its own | `deprecated` `dropped` `abandoned` `cancelled` `rejected` `obsolete` `superseded` `duplicate` `wontfix` |

- `[done-deprecated]` was given up. This is the only case in which a later word wins.
- `[backend] Search` names no state: the program judges from the conversation how far it is.
- `[text](address)` is a link and not a mark.

## To-do lists: `TODO.md`, `BACKLOG.md`, `TASKS.md`

In the project folder or in `docs/`. Every box at the outermost level is a card.

```markdown
- [ ] [next-api] **Export as a spreadsheet**: customers ask for it every month.
  - [ ] Choose the columns
  - [ ] Test with 100,000 rows
- [ ] [WIP-api] Paging
- [x] Sort by name
```

- The bold part is the title, 60 characters at most. The rest of the line is the note, up to 400.
- Boxes one level deeper are the steps: 40 at most, 160 characters each.
- Without a mark, an open box is planned and a ticked one is done.
- More than 150 cards in one file: the file becomes a single card. Move what is finished to the change log before that.
- A changed text is a new card, and the place the user gave the old one is lost. So do not polish the words of
  entries without a reason.

## Plans: `PLAN.md`, `ROADMAP.md`, `docs/plans/*.md`

One card per file, with its progress. Use one file for each larger feature, and give it a heading and boxes:

```markdown
# Export as a spreadsheet

Goal, decisions and what is not part of it.

- [x] 1. Columns chosen
- [ ] 2. Export in the background
- [ ] 3. Both languages, documents, tests
```

- `PLAN.md` and `ROADMAP.md` are read at once. The user chooses files in `docs/plans/` once under “Plan files”, so
  tell them when you add one.
- A plan without boxes waits under “To be sorted”.
- A work tree or another branch has its own copy of these files. The board reads the folder that the user manages.

## What the board finds in your answers

- Lines that start with `[todo]`, `[next]` or `[idea]`.
- Lists under a heading such as “Not done yet” or “Next steps”.

So put only real open work there. Write each line so that it can be understood without the conversation:
“[todo] Export: test with 100,000 rows”, not “[todo] test it”. Do not use these marks for work that is already on the
board, and do not write `[WIP]` or `[done]` in an answer to describe other conversations.

The user decides whether conversations are read at all. If they are not, plan files are the only way to the board.
