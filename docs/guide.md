# Guide

[Italiano](guide.it.md)

What you can do with Talea today, and what to expect. Clone, fetch and push come with the next version: for
now use the terminal, and Talea shows the result by itself.

## The first change

Opening a repository never runs its programs. Before the first change Talea lists those that would start,
such as hooks, Git LFS and signatures, with the settings that can start others, and asks whether you trust
them. If there are none it does not ask. If something changes, even just by switching to a branch with
different hooks, it asks again, and until then what is new stays off.

## Commits

The first row of the graph is your local changes. When you select it, the files to stage and the message are
on the right.

- **Stage:** move over a file to see its commands. If nothing is staged, the commit takes everything.
- **Only some lines:** open the file and click the lines, with `Shift` for a range.
- **Hooks:** you can interrupt a commit while a slow one runs. If it refuses, you read why.
- **Amend the last commit:** if you already pushed it, Talea warns you.

## Branches and history

Right-click a branch, a commit, a stash or a tag to see what you can do with it, next to the name `git` uses.
Double-click a branch to switch to it. Drag a branch onto another to choose between a merge and a rebase: one
of the two must be the branch you are on.

If some local changes are in the way, Talea offers to put them aside and brings them back at the end. If they
clash with what arrived, they stay among the stashes. If Talea closes halfway, it offers to take them back the
next time.

It cannot put aside ignored files, nor files whose changes you hid from Git (`skip-worktree` or `assume-unchanged`).
If an operation were to overwrite them it does not start, and tells you which ones they are.

If you create commits while you are on no branch and then switch away, the graph no longer shows them: Talea
tells you, and Undo takes you back there.

## Conflicts

When two versions of a file clash, a bar on top says what is missing. For each file:

- keep the version of one of the two branches, called by their names;
- or open it in your editor, save it and choose "Mark as resolved".

You can change your mind by pressing the chosen version again. In the end you complete the operation, or you
abandon it and the branch goes back to how it was before starting: your other local changes stay. This also
works for a merge you started in the terminal.

A rebase you started in the terminal can stop between two commits, for example because a check fails. Then fix
it, create a commit and continue. If you abandon it instead, Undo takes you back to that commit.

The editor is the one you chose in Git. If it runs in a terminal, Talea asks which one to use among those it
finds.

## Undo

`Ctrl Z`, or the button on top, goes one step back: branches, staged files and your files, byte by byte.

- If something changed there in the meantime, Talea refuses instead of overwriting it.
- It works while Talea stays open, and only for what you did with it.
- While a merge or a rebase is paused, it works for the choices on conflicts and for discarded files.
- New files that you discard also go to the trash. If together they exceed 100 MB, you find them only there.

## Command log

The **Log** button, at the bottom right, shows the Git commands as Talea runs them: which action they serve, how long
they take and how they end. When one is refused, what Git or the hook answered is right below.

- Drag its top edge to change its height. The title collapses the log to a bar with the last command, and expands it
  again; the × closes it.
- **Changes** shows only the commands that can change the repository, **All** also those that read it.
- "Exit 1" is not always an error: a merge with conflicts ends that way, and commands that only read use it to say "no".
- "+ data" marks the commands to which Talea sends more than you see, such as the message of a commit.
- Passwords in addresses are hidden, and the options that keep a repository from starting its own programs are left out.
- It keeps the last 500 commands of each kind, and forgets them when Talea closes.

## Keys

| Key | What it does |
|---|---|
| `↑` `↓` | move through the commits |
| `Enter` | opens the first file of the selected commit |
| `Esc` | goes back |
| `/` | searches; `Enter` and `Shift Enter` move between the results |
| `Ctrl Enter` | creates the commit while you write its message |
| `Ctrl Z` | undoes the last change |

On macOS use `⌘` instead of `Ctrl`.
