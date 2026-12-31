import type { QuestionMessages } from './question-messages';

export const questionsEn: QuestionMessages = {
  recoverable: 'You can go back with Undo for as long as Talea stays open.',
  discard: {
    title: (files, first) =>
      files === 1 ? `Discard the changes to ${first}?` : `Discard the changes to ${files} files?`,
    changed: 'The content goes back to the staged one or, if there is none, to the last commit.',
    added: 'It has never been in a commit, so it will go to the trash.',
    mixed: 'The content goes back to the previous one. Files never committed will go to the trash.',
    yes: 'Discard',
    no: 'Keep them',
  },
  discardLines: {
    title: (lines) => (lines === 1 ? 'Discard this line?' : `Discard these ${lines} lines?`),
    explanation: 'They go back to what is staged or, if there is nothing, to the last commit.',
    yes: 'Discard',
    no: 'Keep them',
  },
  discardAll: {
    title: 'Discard all local changes?',
    explanation: (files) =>
      `${files === 1 ? 'One file goes' : `${files} files go`} back to the last commit, even if staged. Those never committed will go to the trash.`,
    yes: 'Discard all',
    no: 'Keep them',
  },
  trust: {
    title: 'Do you trust this repository?',
    explanation:
      'So far Talea has only read it. When changing it, Git also does what was chosen by whoever prepared it.',
    programs: 'Programs it can run',
    settings: 'Settings that can run others, make it work elsewhere, or affect your work',
    empty: '(no value)',
    areChanged: 'They have changed in the meantime: check them again before deciding.',
    hint: 'You will be asked only once, and again if something changes.',
    moments: {
      'pre-commit': 'Before every commit',
      'prepare-commit-msg': 'While preparing the message',
      'commit-msg': 'After the message is written',
      'post-commit': 'After every commit',
      'pre-merge-commit': 'Before recording a merge',
      'post-merge': 'After every merge',
      'pre-rebase': 'Before every rebase',
      'post-rewrite': 'After rewriting commits',
      'post-checkout': 'After switching branch',
      'pre-push': 'Before every push',
      'post-index-change': 'Whenever the stage changes',
      'reference-transaction': 'Whenever a branch moves',
      hooks: 'Hooks that Talea cannot read',
      rebase: 'When the paused rebase goes on',
      sequencer: 'When the paused operation goes on',
    },
    yes: 'I trust it, go on',
    no: 'Do not change it',
  },
  identity: {
    title: 'What name goes on your commits?',
    explanation: 'Git does not know your name and email yet: they appear in every commit.',
    name: 'Name',
    email: 'Email',
    everywhere: 'Use them for all your repositories on this computer',
    yes: 'Save and create the commit',
    no: 'Not now',
  },
  amendPushed: {
    title: 'Change a commit that was already pushed?',
    explanation: (upstream) =>
      `The last commit is already in ${upstream}. Changing it makes your branch diverge, and whoever has already fetched it will have to fix that.`,
    yes: 'Change it anyway',
    no: 'Leave it as it is',
  },
  inTheWay: {
    title: 'Local changes are in the way',
    files: 'Changes to these files would be overwritten:',
    others: (count) => (count === 1 ? 'and one more file' : `and ${count} more files`),
    explanation:
      'Talea can put them aside and bring them back at the end. If they would conflict, they stay in a stash.',
    yes: 'Put them aside and go on',
    no: 'Do not go on',
  },
  name: 'Name',
  problems: {
    empty: 'Type a name.',
    invalid:
      'Git does not accept this name: it may contain characters such as ~ ^ : ? * or two dots in a row.',
    taken: 'It already exists, or another name leaves no room for it.',
  },
  newBranch: {
    title: 'New branch',
    start: (commit) => `Starts from ${commit}`,
    example: 'feature/name',
    switch: 'Switch to the new branch now',
    yes: 'Create the branch',
    no: 'Close',
  },
  renameBranch: {
    title: (name) => `Rename ${name}`,
    newName: 'New name',
    yes: 'Rename',
    no: 'Close',
  },
  deleteUnmerged: {
    title: (name) => `Delete ${name}?`,
    explanation: (commits) =>
      commits === 1
        ? 'It contains a commit that is in no other branch.'
        : `It contains ${commits} commits that are in no other branch.`,
    yes: 'Delete the branch',
    no: 'Keep it',
  },
  newTag: {
    title: 'New tag',
    on: (commit) => `On ${commit}`,
    example: 'v1.0.0',
    message: 'Message, optional',
    yes: 'Create the tag',
    no: 'Close',
  },
  dropStash: {
    title: 'Delete these changes put aside?',
    yes: 'Delete them',
    no: 'Keep them',
  },
  newFolder: {
    title: (branch) => `Open ${branch} in another folder`,
    explanation:
      'Two branches open at once, each in its own folder: git links them to the same repository.',
    folder: 'Folder to create',
    choose: 'Choose where…',
    yes: 'Create and open',
    no: 'Close',
  },
  removeFolder: {
    title: 'Delete this folder?',
    explanation:
      'The branch stays. Files ignored by Git, such as local settings, go away too, and Undo cannot bring them back.',
    yes: 'Delete the folder',
    no: 'Keep it',
  },
  rewritePublished: {
    title: 'Rewrite commits that were already sent?',
    explanation: (commits) =>
      `${commits === 1 ? 'One commit is' : `${commits} commits are`} already in a remote: whoever uses it would end up with two versions of the same story.`,
    yes: 'Go on anyway',
    no: 'Leave it as it is',
  },
  resetHard: {
    title: (head, commit) => `Move ${head} back to ${commit} and discard everything?`,
    explanation:
      'Later commits leave the branch and local changes are lost. Only new files that were never staged stay.',
    yes: 'Discard everything',
    no: 'Leave it as it is',
  },
  abandonPaused: {
    title: {
      merge: 'Abandon the merge?',
      rebase: 'Abandon the rebase?',
      cherry_pick: 'Abandon the copy?',
      revert: 'Abandon the opposite commit?',
      apply_patches: 'Abandon the patches?',
      work_return: 'Undo the pull?',
    },
    explanation: (paused) =>
      paused === 'work_return'
        ? 'Branch and files go back as they were. If you have already written something to combine the two versions, you will find it in Stashes.'
        : 'The branch goes back to how it was before starting. What you wrote in the conflicting files will be in Stashes, and other local changes stay.',
    no: 'Keep working on it',
  },
  skipPaused: {
    title: 'Skip this commit?',
    explanation:
      'Its changes stay out of the branch, and the versions you chose for its conflicts are lost. What you wrote by hand will be in Stashes, and other local changes stay.',
    yes: 'Skip the commit',
    no: 'Keep working on it',
  },
  leaveDrafts: {
    title: 'Go on without what you have not saved?',
    explanation:
      'You chose or wrote something in these files after saving them. Going on now leaves it out.',
    yes: 'Go on',
    no: 'Back to the file',
  },
  editor: {
    title: 'With which editor?',
    explanation:
      'You have not chosen an editor in Git, or it only opens in a terminal. Talea will remember your choice.',
    nothingFound:
      'You have not chosen an editor in Git, or it only opens in a terminal, and no other was found on this PC.',
    elsewhere: 'To use another one, tell Git:',
    yes: 'Use this one',
    no: 'Close',
  },
};
