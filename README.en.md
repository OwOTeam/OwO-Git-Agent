# <img src="web/public/icon.svg" alt="" width="40" align="center"> OwO! Git Agent (Community)

[简体中文](README.md) · **English**

**See at a glance what your agents are doing. See what Git will change before it changes anything.**

OwO! Git Agent is a Git client that runs on your own computer. Its desks show which project Claude Code and Codex are working in, how far they have come, and whether they are waiting for you. A commit, merge, rebase or push, yours or theirs, is first rehearsed on a copy. It only runs after you have seen the result and agreed.

![Desks: the lead conversation and the ones it started each have a desk, and what needs you is listed at the top](docs/images/glass-desks-en.png)

The **Community edition** is free and open source under the AGPL-3.0, see [Author and license](#author-and-license). Current version: 1.0.0 (Big Bang). Packages are for 64-bit Windows and Linux. On macOS you can build it from source.

[Install](#install) · [Get started in five minutes](#get-started-in-five-minutes) · [User guide](https://github.com/OwOTeam/OwO-Git-Agent/wiki) · [Reference](#more-documentation)

## What makes it different

### Desks: see what your agents are doing

- **Who does what.** The lead conversation sits in the middle, with the conversations and subagents it started around it. Each one says whether it is working, done, failed or waiting for your answer.
- **For you.** Questions to answer and Git operations to approve come first, one click away.
- **Look back.** Drag the time or replay any part of today to see how they shared the work and when they merged.
- **Will the quota last?** See what is left of each subscription and whether it lasts until the reset at the present pace. At the line you keep for yourself, no new task starts.

### Rehearse first, then act

1. **It runs on a copy.** Your files and branches stay untouched.
2. **You see before and after:** what the branches will look like, whether there will be conflicts, what would be lost, and who can see it after a push.
3. **It runs only if you agree.** If the project changes in the meantime, it is rehearsed again and you are asked again.
4. **A backup comes first.** You can go back under "Branches and backups".

Agents go through the same gate. Tasks started from the program stop and ask before they commit, merge or push. For the Claude Code and Codex sessions you start in your own terminal, turn on "Ask before Git", and they wait for you too. This is a reminder, not a guarantee: Git commands hidden inside a script are not caught, and while the program is closed, commands run directly.

![Claude Code wants to reset a branch: read the command and compare before and after, then decide](docs/images/glass-ask-before-git-en.png)

### And more

| Feature | What it does |
| --- | --- |
| [Hand out tasks](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Agent-Tasks) | Write one sentence, choose a model and permissions. Use your Claude Code or Codex subscription, your own API, or a local model. Review the changes, then accept them or take them back |
| [A board that fills itself](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Board-and-Labels) | Conversations, `TODO.md` and plan files become cards, including what was put off for later |
| [Agents ask each other](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Conversations-and-Desks) | Within a project, Codex can read a conversation of Claude Code or ask it a question. You are asked first, and can withdraw permission at any time |
| [Conflicts you can understand](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Pull-Push-and-Conflicts) | Merge and rebase side by side, with the number of conflicts each would bring. Both sides are named by where they come from, so there is no guessing which one is "ours" |
| [Secrets are stopped](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Git) | What looks like a key is held back before a commit or push |

![Resolving a conflict: each side names the branch it comes from](docs/images/glass-conflict-en.png)

## The basics

- **Everyday Git:** stage whole files or parts of them, browse the history and who wrote each line, and manage branches, tags, submodules and work trees.
- **Files:** view, edit and compare them, with previews of images, PDFs, Office files and archives.
- **GitHub:** Actions, pull requests, issues and the wiki in the same window.
- **AI is optional.** Rehearsals, backups and the board work without any model.
- **Two interfaces:** Glass (the default) and Classic. Both come in English, Chinese and German, in light, dark or like your system.

The projects and names in the pictures are made up.

## Install

Install Git 2.45 or later first. Download the file for your system from the [releases page](https://github.com/OwOTeam/OwO-Git-Agent/releases/latest).

On **64-bit Windows**, double-click `owo-git-agent-v<version>-windows-setup.exe`. The app opens when installation finishes. You can uninstall it from Settings → Apps → Installed apps and keep your settings and data.

SmartScreen warns that the installer is unsigned. After checking that you downloaded it from the releases page above, choose “More info → Run anyway.” With Smart App Control on, Windows blocks this unsigned installer.

On **64-bit Linux** (glibc 2.35 or later, such as Ubuntu 22.04), download the archive ending in `x86_64-unknown-linux-gnu.tar.gz`, extract it, and run this in the extracted folder:

```bash
./owo-git-agent install --shell window
```

Then open "OwO! Git Agent (Community)" from the menu of your system. You can delete the archive and the extracted folder. `window` is the program's own window and takes about 320 MB. Without `--shell window` the interface opens in your browser.

Older releases have no Windows installer. Use the archive ending in `x86_64-pc-windows-msvc.zip` instead: extract the whole folder, open PowerShell in it, and run `.\owo-git-agent.exe install --shell window`.

For updates, removal, file locations, and building from source, see [Installation, commands and data](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Install-and-Commands).

## Get started in five minutes

1. **Add projects.** A guide opens the first time. Choose a folder, and the Git projects in it are found for you to select.
2. **Look at your changes and commit.** Under "Changes", click a file to see the difference, stage what you want, write a message and commit.
3. **See the result before you merge.** Under "Branches and backups", choose a branch to merge. Check the outcome and any conflicts, then decide.
4. **Watch your agents.** Open "Board → Desks" and allow the program to read conversations. The Claude Code and Codex sessions at work take their seats.
5. **Have them ask you first.** Turn on "Ask before Git" at the desks. From then on, a window asks you before an agent in the terminal commits or pushes.
6. **Hand out something small.** Under "Board → Tasks", write one sentence and choose a model and permissions. Review the changes before you accept them.

The [user guide](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Getting-Started) explains each step with pictures.

## More documentation

| Looking for | Go to |
| --- | --- |
| How to use it, step by step | [User guide](https://github.com/OwOTeam/OwO-Git-Agent/wiki), [frequently asked questions](https://github.com/OwOTeam/OwO-Git-Agent/wiki/FAQ) |
| Command line, shortcuts, updates, removal, where data is kept | [Reference: installation, commands and data](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Install-and-Commands) |
| Submodules, work trees, rehearsals, signing, backups | [Reference: Git operations](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Git) |
| File formats with a preview, ignore rules | [Reference: files and preview](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Files-and-Preview) |
| The GitHub pages and wiki sync | [Reference: GitHub and wiki](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-GitHub-and-Wiki) |
| Supported models, how usage is counted, the MCP market | [Reference: AI services](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-AI) |
| Task permissions, reserves, supported agents, the skill pack | [Reference: agents](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Agents) |
| Labels and rules of the board | [Reference: board](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Board) |
| Queueing builds and tests | [Reference: queue](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Reference-Queue) |
| What goes online, and to whom | [Privacy](https://github.com/OwOTeam/OwO-Git-Agent/wiki/Privacy) |
| Contributing (in Chinese) | [Design](docs/DESIGN.md), [API](docs/API.md), [decisions](docs/adr/), [change log with an English summary](docs/CHANGELOG.md), [development rules](CLAUDE.md) |

## Author and license

Developed by HanskiJay ([Tommy131](https://github.com/Tommy131)) of [OwOTeam](https://github.com/OwOTeam). Send questions and ideas from the feedback page in the settings, or write to support@owoblog.com. If you like the program, give it a star.

The **Community edition** is free and open source under the [GNU AGPL 3.0](LICENSE) with [additional terms](NOTICE), Copyright 2026 OwOTeam. You may use, change and share it, also commercially, on these conditions:

- **It stays open.** If you share a changed version, or let others use it over a network, give its users the source code under the same license.
- **Say where it comes from.** Keep the copyright notices, show "Based on OwO! Git Agent by OwOTeam" in the interface, and mark your version as changed. This also holds if you give it another name.
- **Names and logos are not included.** Use "OwO!", "OwO! Git Agent", "OwOTeam" and the logos only to say truthfully where the program comes from.
- **You cannot publish your source code?** Ask for a commercial license: support@owoblog.com.

Third-party content keeps its own licenses. See the [notices](docs/THIRD_PARTY.md) and the full list in the program under "Settings → About".
