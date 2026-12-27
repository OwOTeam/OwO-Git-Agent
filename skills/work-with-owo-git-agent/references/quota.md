# Subscription quotas in detail

`quotas` only reads, takes no arguments, and answers in every folder, also outside of projects. It reports each installed
agent's subscription limits: `length`, `scope` (when tied to one model), `left_percent`, `resets_at` (with timezone),
`lasts` (`enough`, `tight`, `runs_out_early`, `used_up`, `unclear`), `read_at`, and for 5-hour and weekly limits the
user's reserve line (`keep` and `reached`).

## What reserve to keep

- Follow `keep` from `quotas`. The user sets it in Settings → AI services (defaults if unchanged: 10% for 5 hours, 5%
  for a week; 0 keeps nothing back). Do not ask again.
- If the user names a different reserve in the conversation, their words win.
- Without the `quotas` tool, ask once before starting larger work, and suggest 10% for 5 hours and 5% for a week.

## When several agents or subagents work together

- The agent handing out work watches the quota: call `quotas` before dispatching work and after each finished piece.
- Write the reserve percentages into each task you hand out. Individual workers do not each need to ask on their own.
- Several conversations on the same account drain the limit faster than any single conversation sees. Read `lasts`,
  not only `left_percent`.

## Assigning work

- Check who still has headroom before dispatching.
- Use a smaller model for small work.
- Do not start an agent from another provider, and do not use pay-as-you-go usage, without the user's explicit yes.

## When near or at the reserve

- Stop handing out new work. Finish at a complete step, not halfway through an edit.
- Report where you stopped, which branch it is on, and when the limit resets.
- For a 5-hour limit, continue after the reset time.
- For a weekly limit, stop when it reaches its reserve and ask the user what to do next.
- Never go past the user's reserve line just to finish a piece of work.

## Beyond the subscription

- Going past a subscription may switch to paid credits. Ask the user before continuing beyond the subscription.

## When quotas cannot be read

- Possible states without fresh limits: `stale` (old reading; name `read_at`), `unreadable`, `signed_out`,
  `not_subscription`, `gateway`, `no_limits`, or `unclear`.
- `unclear` with `never_read`: nobody has looked at it in the program yet. Ask the user to open “Settings → AI
  services” once.
- Say plainly which state it is and ask the user to keep an eye on it. Never invent numbers, and never treat a missing
  reading as 0.
- Antigravity is in `quotas`, split by group name in `scope` (for example `Gemini Models`, `Claude and GPT models`). Models in the same group share one limit.
