# Guide

[Italiano](guide.it.md)

What you can do with Talea today, and what to expect.

## Cloning

**Clone a repository…** is on the first screen, and in the menu that opens from the name of the repository. It
takes an address (`https://…`, `git@…` or a folder of this computer) and the folder to put it in. With a
connected account you find your projects, the most recent first, and search them by name. If you interrupt it while
it downloads, nothing is left on the disk.

The whole history can arrive while some files are missing, for example when the Git LFS server is down. The
repository stays: the missing files look deleted, and discarding those changes tries again.

If your Git has known flaws in cloning, Talea warns you. They are fixed since version 2.56.1.

## GitHub and GitLab accounts

The button at the top right connects an account. Talea shows a code and opens the page of the service: type it there
and confirm. It never sees your password. It receives a permission and keeps it in the keychain of the computer.
Disconnecting the account, Talea forgets it: to take the permission away for good use the page of the site that Talea
opens for you.

With a connected account:

- you clone by choosing among your projects;
- Git uses it to receive and send, if it does not already know a password of yours;
- you see the [pull requests](#pull-requests), and whoever writes the commits has the picture of their account. Those
  without one keep their initials. Pictures only come from the server of the account.

Only confirm a code that Talea has just shown you: if somebody else sends you one, ignore it.

For a company GitLab server, or if your organization on GitHub has not approved Talea, connect with a personal token.
If that GitLab is only a folder of a server, as in `https://example.com/gitlab`, the account is used for merge requests
but not for Git, which could hand it to the pages of others too: there it keeps asking you for the password.

For now there is room for one account on each server.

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

## Receiving

**Pull** downloads the new commits of the branch you follow and joins them to yours. The other branches and the tags
arrive right after: if the server does not answer, or asks for a password every time, Talea tells you. Whether it merges
or rebases comes from your Git configuration, otherwise it merges; the arrow beside it lets you choose, or only
download. While it downloads you can keep working, or interrupt it.

**Changes that are not in a commit yet** need nothing first. Talea:

1. finds which of your files are in the way, and puts aside only those;
2. joins the commits that arrived;
3. puts your changes back in their place, staged or not.

If you and a colleague changed the same lines, a bar on top lists the files: keep your changes, keep what
arrived, or combine them line by line. Yours also stay in a stash until you press "Done". "Undo the pull"
takes everything back, and so does `Ctrl Z` after a pull that went well: what you wrote to combine them is in
Stashes.

- If a file arrives that you have among the ignored ones, such as `.env`, the pull does not start and tells
  you which one to move.
- If somebody rewrote the remote branch, Talea says so before joining: otherwise the commits that were taken out
  would come back.
- Some filters leave part of a file out of the commits: `nbstripout`, for example, the results of a notebook. When one
  of those files is replaced its previous version goes to the trash, because Git could not give it back. This is true
  for every operation, not only for a pull.
- While you look at it, Talea checks every 5 minutes whether there is something new. It starts after the first
  time you use the remote in that repository, and you can turn it off from the menu beside Pull.

## Sending

**Push** sends your commits. The first time it asks where to publish the branch, and under which name.

- If the remote has commits you do not have, it sends nothing: it shows them, and offers "Pull, then push".
- If the repository is set to push elsewhere, or to several addresses at once, it shows them first. With more
  than one remote it always does, the first time. If you do not recognize them do not push: whoever prepared the
  repository would receive your work.
- If you corrected commits you had already sent, it offers to overwrite the remote branch and shows what would
  disappear. If somebody sends something else in the meantime, it stops.
- Tags are sent from the menu beside Push, or with a right-click on one of them. A right-click on a remote branch
  lets you delete it for everybody.
- A push cannot be undone: the commits are already on other people's computers.

## Pull requests

If the repository is on GitHub or GitLab, the open ones are listed above the branches. GitLab calls them merge requests.
A dot marks those waiting for your review, and beside each you see how its checks are going. If you work in a fork they
are the ones of the project it comes from, and you can switch to yours.

Choose one, and on the right you read its description, checks, reviews and the files it changes, which open like those
of a commit. From there you can:

- **try it**: Talea switches to its branch, even when it comes from somebody else's fork. If that name already belongs
  to other commits here, it uses a branch with the number of the request, such as `pr/12`. If it brings programs with
  it, such as a hook, they do not start until you have seen them;
- **approve it**, **ask for changes** or **comment**. The review is about the commits you are looking at;
- **merge it**, with a merge, in a single commit or with a rebase, as the project allows. It takes place on the service
  and counts for everybody, so Undo cannot go back.

What you try, approve or merge is always what you have seen. If other commits arrive while you are looking at a request,
or it is sent into another branch, Talea tells you and waits until you have looked at them.

**+** proposes the branch you are working on. Title and description start from your commits; choose where it goes,
whom to ask for a review, and whether it is still a draft. If the remote lacks something, Talea sends it first.

Comments on single lines are still read and written on the site: "Open on GitHub" takes you there.

## Remotes

In the panel on the left, **Remotes** lists the other places where the repository lives. `+` adds one, a
right-click renames it, changes its address or removes it. A right-click on a branch of yours lets you choose
which remote branch it follows.

On Windows and macOS two branches that differ only in capital letters, such as `Main` and `main`, are one file for Git.
Talea downloads the main one, or the one you follow. If it cannot know which one is yours it downloads neither, because
one could pass for the other: beside the remote you read which ones they are. To see them, one has to be renamed in the
remote. When a remote branch loses its place, its last commits stay for three months: in the terminal,
`git for-each-ref refs/talea/kept` lists them.

**Passwords and keys** are the ones Git already uses: Git Credential Manager, the keychain, the SSH agent, and then
the connected account. If they are missing Talea asks for them, and hands them to Git without writing them in an
address, in the log or in a file. GitHub does not accept the password of your account: you need a connected account,
or a [personal token][token]. The first time you connect to an SSH server, compare its fingerprint with the one the
service publishes.

If you write a password inside an address, Talea takes it out and uses it until you close it. A remote can also be a
folder of this computer: if you did not choose it yourself, it appears in the question about trust, because Git would
run its hooks.

[token]:
https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens

## Conflicts

When two versions of a file clash, a bar on top says what is missing, and the files to resolve are on the right. Click
one to open the conflict editor, with the two versions side by side and the result below.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/conflict-dark.png">
  <img src="images/conflict-light.png" alt="The conflict editor: the versions of the two branches side by side, and the result below">
</picture>

- What only one side changed is already joined, and marked with the colour of its branch.
- Where they clash, take the lines of one side, of both or of neither: the side you take first comes first. Clicking a
  line takes only that one. "As it was before" shows those lines before the two sides changed them.
- You can write in the result, anywhere. `Ctrl Z` takes back a choice, or what you have just typed.
- If two versions look the same, a note says why they clash: how their lines end, or how the file ends.

When every clash is decided, save: the file is marked as resolved and the next one opens. If one side deleted the file,
you choose whether to keep it. Files that are not text, are very large or are kept elsewhere by Git LFS are chosen
whole.

| Key | What it does |
|---|---|
| `Space`, `Tab` | takes the lines of a side, goes to the other side |
| `↑` `↓` `←` `→` | move among the lines: `Enter` takes one |
| `Alt ↓`, `Alt ↑` | next clash, previous clash |
| `Ctrl Enter` | saves |
| `Esc` | goes back to the graph |

What you chose stays while Talea is open, even if you go and look at something else or open another repository. Until you
save it the list says "Unsaved draft", and Talea reminds you before completing the operation or closing. If you had
already corrected the file by hand, the editor tells you: saving replaces your text, and Undo brings it back.

Without opening a file you can also:

- keep the version of one of the two branches, called by their names. It counts where they clash: what both changed
  elsewhere in the same file stays. Press it again to change your mind;
- open it in your own editor, save it and choose "Mark as resolved".

In the end you complete the operation, or you abandon it and the branch goes back to how it was before starting: what
you wrote in the conflicting files is in Stashes, and your other local changes stay. This also works for a merge you
started in the terminal.

If during a rebase you keep only what arrived, nothing is left of your commit. Talea tells you, and you decide
whether to skip it. When you skip a commit, too, what you wrote on its conflicts is in Stashes.

A rebase you started in the terminal can stop between two commits, for example because a check fails. Then fix
it, create a commit and continue. If you abandon it instead, Undo takes you back to that commit.

Your own editor is the one you chose in Git. If it runs in a terminal, Talea asks which one to use among those it
finds.

## Undo

`Ctrl Z`, or the button on top, goes one step back: branches, staged files and your files, byte by byte.

- If something changed there in the meantime, Talea refuses instead of overwriting it.
- It works while Talea stays open, and only for what you did with it. A push cannot be undone.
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

## Settings

The gear at the top right opens the settings, also from the first screen.

- **Language**: English or Italian. Talea starts in English, whatever the language of your computer.
- **Appearance**: light, dark, or like the system.

Every choice takes effect at once. The window and each browser remember their own.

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
