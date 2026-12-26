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
| Given up, a list of its own | `deprecated` `dropped` `abandoned` `cancelled` `rejected` `obsolete` `superseded` `duplicate` `wontfix` |

- `[review]` is for work that you have finished and the user still has to check. Only the user says that it is done.
- Two kinds of words win wherever they stand: given up first, then the archive. So `[done-deprecated]` was given up and
  `[done-archived]` is in the archive.
- `[backend] Search` names no state: the program judges from the conversation how far it is.
- `[text](address)` is a link and not a mark.
- Exclamation marks say how important something is, `!` to `!!!`: `[!!api] Paging`, `[!!!review] Sign-in`, or `[!!!]`
  alone. The board shows the important first. The user decides what is important, so do not add or remove them on your
  own.
- The user can add labels on the board, which may write them into your line of the file. Keep what you find there.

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
- Without a mark, an open box is planned and a ticked one is done. A tick ends `[WIP]` and `[review]`, too. Only
  `- [x] [archived]` is in the archive and `- [x] [deprecated]` was given up.
- Boxes that were ticked before the board first read the file share one card, if there are at least two. What gets
  ticked later keeps a card of its own.
- More than 150 cards in one file: the file becomes a single card. Move what is finished to the change log before that.
- Another mark, or a tick, leaves the card what it is, with all that the user added to it. A changed text is a new
  card, and all of that is lost. So do not polish the words of entries without a reason.
- A file with another name or in another folder keeps its cards, if it moves in one step (`git mv`) and most of its
  lines stay as they are. Do not copy it first and delete the old one later: if the board is read in between, all of
  its cards are new.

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

## What the user sees of your work

Next to the cards, the board lists the conversations of the project, as a list, a map and a timeline. It is read from
the records that Claude Code and Codex keep anyway, so there is nothing to report. These habits make it clear:

- **Keep a task list** for work with several steps. The step in progress is shown as what you are doing now.
- **Describe every command that you run in the background**, in a few words that make sense alone: “Test the engine”, not
  “Run it”. The user sees these words, and on demand the command. Never write a secret into a command: the program hides
  the kinds it knows, and it does not know all.
- **Give subagents and sessions that you start a title** that names their part of the work.
- **Change files with the tools for it.** Files that a command changed are missing in the list and in the warning about
  two conversations at the same place.
- **End your turn so that the user can see how it came out.** Each conversation shows this, and it is read from the
  record: a question in your last line means that you wait for an answer, and open steps in your task list mean that you
  have stopped halfway. So tick what is done, and ask your question last. A title with `[WIP]` or `[paused]` says that
  the work goes on, also after your last words; with `[done]` it is over.
- A task on the board can be given to a conversation. Then the card says so, and you need not write your name into it.

## What the board finds in your answers

- Lines that start with `[todo]`, `[next]` or `[idea]`.
- Lists under a heading such as “Not done yet” or “Next steps”.

So put only real open work there. Write each line so that it can be understood without the conversation:
“[todo] Export: test with 100,000 rows”, not “[todo] test it”. Do not use these marks for work that is already on the
board, and do not write `[WIP]` or `[done]` in an answer to describe other conversations.

The user decides whether conversations are read at all. If they are not, plan files are the only way to the board.
