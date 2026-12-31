# Changelog

Every version of Talea, newest first.

## 0.5.0 — unreleased

- Talea starts in English for everybody. The new settings, behind the gear at the top right, hold the language, English
  or Italian, and the theme.
- Conflicts have an editor. The two versions are side by side and the result is below: take one side, both or single
  lines, or write in it. It works for merges, rebases, copied commits, stashes and pulls, also from the keyboard alone.
  Line endings and encoding stay as they were, and what you had already corrected by hand comes back with Undo. A draft
  you have not saved stays while Talea is open, and Talea reminds you of it before going on or closing.
- Security: a repository prepared on purpose could make Talea put one of its files anywhere in your copy, for example as
  a Git hook, as soon as you opened it or switched to one of its branches. No published version was affected. If you
  built Talea from `main` between 28 and 31 December 2026, update it, and look at `.git/hooks` in the repositories of
  others that you opened with it.
- Security: an archive that already contains the data of Git could keep them where a branch can write, and start a program
  when you switched to it. Talea does not open such a repository, and shows the links that lead out of those data.
- Choosing a version while the terminal goes on with the same rebase, or commits everything, no longer gets in its way.
  The file is always in the folder, and a conflict that is over never takes the place of the next one.
- Undo reopens a file you had marked as resolved even if you have edited it since, and leaves your text alone.
- A rebase started by Talea always uses the usual method of Git, even if `rebase.backend` says `apply`: with that one,
  skipping a commit could lose a file staged in that very moment.

## 0.4.0 — unreleased

Talea now works with GitHub and GitLab. An editor for conflicts comes next.

- Connect an account by typing a code on the site, or with a personal token for company GitLab servers. Talea never sees
  your password, and keeps the permission in the keychain of the computer. Git uses it when it knows no password of
  yours, but not for a GitLab that shares its server with other sites, as in `https://example.com/gitlab`.
- Clone by choosing among your projects.
- Open pull requests, or merge requests, are listed above the branches, with their reviews, checks, files and
  differences. Try one with a click, even from somebody else's fork: nothing it brings starts before you have seen it.
- Propose the branch you are on, also as a draft or from a fork, and ask for a review. Missing commits are sent first,
  and what you wrote is kept if something goes wrong.
- Approve, comment, ask for changes and merge. What you try, approve or merge is always what you have seen: if a request
  changes while you are looking at it, Talea tells you and waits.
- Whoever writes the commits has the picture of their account, downloaded only from its server.
- A pull that touches changes not in a commit yet takes a third less time, and so does undoing it.
- When a filter such as `nbstripout` leaves part of a file out of the commits, that part no longer disappears: before
  the file is replaced, or if your changes stay in a stash, its whole version goes to the trash. Talea tells you at the
  end, even if you closed it in the meantime.
- A pull receives only the branch you follow, so it is faster when others have sent a lot. Their branches and the tags
  arrive right after, without making you wait. If your branch is gone from the remote, Talea says so.
- On Windows and macOS two remote branches whose names differ only in capital letters, such as `Main` and `main`, are
  one file for Git: the second could take the place of the first, and then every pull was refused. Talea keeps the main
  one, or the one you follow, always under the name it has in the remote. When it cannot tell which one is yours it
  downloads neither, and says so. A tag you have not sent yet is never replaced.
- A remote branch or tag that Windows does not allow, such as `aux` or one with a very long name, no longer stops every
  pull and every clone. Neither can a branch called `main.LOCK`, which for Windows and macOS is the file Git uses to
  reserve `main`.
- When a remote branch is gone and something else needs its place, Talea keeps its last commits for three months.
- A clone tells you if it could not write the main branch, instead of leaving an empty repository.
- Remotes whose name contains a slash, such as `team/fork`, show their own branches.
- A repository that receives in an unusual way, for example pull requests in the place of the main branch, says so
  before you trust it.
- A commit message with lines that start with `#`, such as `#42 Fix the pump`, stays as you wrote it when a rebase or a
  copy goes on after a conflict. Git alone takes those lines for its own comments, and drops them without a word.
- Skipping a commit that Git had not even been able to start, because a file was in the way, now leaves it out.
- A file you stage from the terminal in the very moment Talea skips a commit stays where it is. Git would put it inside
  a commit of the rebase, or take it away with the copy you gave up.
- Undo gives up a stash or a new branch only when your files are really back. With a file held open by another program,
  Git says that it went back even when it did not.
- Undo no longer takes away a file you saved, or a commit you made from the terminal, in the very moment an operation
  was finishing. The same goes for what you wrote about a merge or a copy, if you concluded it from the terminal.
- While a commit made from the terminal is running, Talea takes no file out of the folder: its hooks always find them.
- If a commit arrives while a branch goes back and your changes are given up, nothing covers it. What you had given up
  and cannot come back is in the trash, and Talea tells you.

## 0.3.0 — unreleased

Talea now works with remotes.

- Clone a repository from the first screen or from the repository menu. An interrupted clone leaves nothing behind, and
  Talea warns you if your Git has known flaws in cloning.
- Pull with changes that are not in a commit yet. Talea puts aside only those in the way, joins what arrived and brings
  them back, staged or not. Where you and a colleague changed the same lines it asks you, file by file, and your version
  stays in a stash until you have finished choosing. Undo takes back the whole pull.
- A pull does not start if it would overwrite an ignored file, such as `.env`, and says so first when the remote branch
  was rewritten.
- Push, publish a branch under the name you choose, send and delete tags, delete remote branches. If the remote has
  commits you do not have, Talea shows them and offers to pull first. It never forces a push by surprise: overwriting a
  remote branch is a separate step, shows the commits that would disappear, and stops if others have arrived.
- If a repository is set to push somewhere you would not expect, Talea shows the addresses before sending anything. With
  more than one remote it always does, the first time.
- Fetch, by hand or every 5 minutes while you look at Talea, only for remotes you have already used.
- Add, rename, move and remove remotes, and choose what a branch follows.
- Passwords, tokens, SSH keys and unknown servers: Git keeps using its own credentials, and when they are missing Talea
  asks for them. A password written inside an address is taken out of it.
- Choosing a version in a conflict no longer takes away what the other side changed elsewhere in the same file.
- When you abandon a merge or a rebase, or skip a commit, what you wrote in the conflicting files is kept in a stash.
  Talea no longer lets Git reset the folder there, so a file you save in that very moment stays.
- If nothing is left of a commit during a rebase, Talea says so instead of letting it disappear.
- Taking back a stash no longer removes the lines of a commit that you had undone in the meantime, and stops before
  covering an ignored file, such as `.env`, that you have written since. If a file that Talea took out of the way does
  not come back exactly as it was, everything returns to its place and Talea says which file it was. Changed files
  outside a sparse checkout, which Git sometimes leaves behind without a word, come back too.
- What is not in a commit yet is always joined line by line, even in the files your team merges with a program of its
  own. With `merge=ours`, often used for lock files, Git drops those changes without a word.

## 0.2.0 — unreleased

Talea now changes local repositories. Cloning, fetching and pushing come next.

- Stage files, blocks and single lines, discard them, create a commit or amend the last one. A commit
  waiting for a hook can be interrupted, and when a hook refuses you read why.
- Create, rename, delete and switch branches; create tags; put changes aside and take them back; open a
  branch in another folder.
- Merge, rebase, cherry-pick, revert and reset, from the menus or by dragging a branch onto another.
- When two versions of a file clash, choose one or open your editor. A bar says what is still missing, also
  for a merge that was started in the terminal.
- Undo with `Ctrl Z`: branches, staged files and the exact contents of your files come back. If something
  changed in the meantime, Talea refuses instead of overwriting it. Commits left without a branch are mentioned,
  and Undo takes you back to them.
- Local changes that are in the way are put aside and brought back at the end. If Talea closes halfway, it
  offers to take them back the next time. Files ignored by git, such as `.env`, are never overwritten, and neither
  are changes hidden from it (`skip-worktree`, `assume-unchanged`).
- Since version 2.38, a `git merge` that fails goes back by itself, and deletes what a stash does not contain. Talea
  works the merge out before touching anything, and writes it in one step that never goes back that way.
- A commit made in the terminal while Talea works, for example during a long hook, stays: Talea takes back only what it
  did itself, and so does Undo. A merge goes on correctly even if Talea is closed in the meantime.
- What you write while a hook runs, while a merge is paused, or in the very moment your changes are put aside, stays: if
  something goes wrong Talea puts back only what git wrote. The same goes for work you take back from a stash in the
  terminal, and your changes come back even if you drop the stash where Talea was keeping them. When you abandon a
  merge you give up your choices on the conflicts, and nothing else.
- A rebase that stops between two commits, for example after a failed check, can go on after you commit a fix.
- A log shows the Git commands as Talea runs them: the action they serve, how long they take, how they end and
  what a hook answered. It can be resized, or collapsed to a bar with the last command.
- Before the first change, Talea lists what the repository could run, hooks and settings, and asks whether you
  trust it. What a branch brings along stays off until you have seen it.
- A folder linked to another branch is deleted without touching what its links lead to: Git 2.37 on Windows
  deletes those files too.
- A repository that claims its files are in someone else's folder is not opened.

## 0.1.0 — 2026-12-26

The first version. **It reads repositories and never changes them**: staging and commits come next.

- The history as a tree, with the branch you are on always as the straight line on the left. Branches can
  be hidden or shown alone.
- Branches, remotes, tags, stashes and work trees, with how far each branch is from the one it follows.
- The changes of a commit, or your local ones, unified or side by side, with syntax colors.
- Search by text, author, SHA, date and path.
- Updates by itself: a commit made in the terminal shows up right away.
- Repositories you do not trust are opened without running the programs they configure.
- The same app in a window or in your browser, in English and Italian, light and dark.
