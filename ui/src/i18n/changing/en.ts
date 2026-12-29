import { describeDone, nameOfChange } from './changes-en';
import type { ChangingMessages } from './messages';
import { pausedEn } from './paused-en';
import { questionsEn } from './questions-en';

function changesTo(files: readonly string[]): string {
  return files.length === 0 ? 'some local changes' : `the local changes to ${files.join(', ')}`;
}

export const changingEn: ChangingMessages = {
  files: {
    stage: 'Stage',
    unstage: 'Unstage',
    discard: 'Discard changes',
    stageAll: 'Stage all',
    unstageAll: 'Unstage all',
    discardAll: 'Discard all',
    nothingStaged: 'Nothing staged: the commit would take everything.',
    everythingStaged: 'Everything is staged.',
  },
  lines: {
    hint: 'Click a line to choose it, with Shift to choose several',
    chosen: (count) => (count === 1 ? '1 line chosen' : `${count} lines chosen`),
    clear: 'Clear choice',
    discard: 'Discard',
    stageFile: 'Stage the file',
    unstageFile: 'Unstage the file',
  },
  commit: {
    subject: 'Commit title',
    subjectHint: 'What changes',
    subjectLength: (length, longest) => `Title: ${length} / ${longest}`,
    body: 'Commit description',
    bodyHint: 'Why, if needed',
    amend: 'Change the last commit',
    commitAll: 'Commit everything',
    commitFiles: (files) => (files === 1 ? 'Commit 1 file' : `Commit ${files} files`),
    running: 'Creating the commit…',
    interrupt: 'Stop',
    refused: 'A hook refused the commit:',
    refusedInSilence: 'A hook refused the commit without saying why.',
    nothingStaged: 'The files went back to what they were in the meantime: nothing to commit.',
  },
  undo: {
    button: 'Undo',
    nothing: 'Nothing to undo',
    paused: 'Complete or abandon the paused operation first',
    next: (change) => `Undo: ${nameOfChange(change)}`,
  },
  notices: {
    done: describeDone,
    undone: (change) => `Undone: ${nameOfChange(change)}`,
    interrupted: 'Commit stopped: nothing changed',
    workStashed: 'The local changes could not be put back: you will find them in Stashes.',
    stagedVersionStashed:
      'A file had a different version staged, which cannot be staged again: it is still in the stash.',
    choicesStashed: 'What you wrote to resolve the conflicts is in Stashes.',
    filesLeftBehind: (files) =>
      `Another program is using ${files.join(', ')}, which stayed as it was during the operation. Close that program, then discard the change you see.`,
    keptInTrash: (files) =>
      `The previous version of ${files.join(', ')} is in the trash, with what a filter does not record in Git.`,
    otherCommits: (count) =>
      count === 1
        ? 'The branch also has a commit that is not in the request: either you added it, or its author removed it.'
        : `The branch also has ${count} commits that are not in the request: either you added them, or its author removed them.`,
    strayCommits: (count) =>
      count === 1
        ? 'One commit was left without a branch: press Undo to go back to it.'
        : `${count} commits were left without a branch: press Undo to go back to them.`,
    blocked: (files) =>
      `Nothing changed, because ${changesTo(files)} would be lost. Commit them, put them aside or move the files elsewhere, then try again.`,
    stillPaused: (files) =>
      files.length === 0
        ? 'The operation is still paused: first stage or discard the local changes.'
        : `The operation is still paused. First stage, discard or move ${files.join(', ')}.`,
    commitFirst: (files) =>
      `The operation is still paused. First commit or discard ${changesTo(files)}.`,
    nothingLeft: 'There is nothing left to record: skip this commit or abandon.',
    conflicts: 'Some files have two versions: choose which one to keep.',
    abandoned: 'Operation abandoned',
    abandonedWithCommits:
      'Operation abandoned. The commits created during the pause are still in the branch.',
    dragHint: 'Drag a branch from or to the one you are working on',
    busy: 'In progress…',
    unchanged: 'Nothing changed: the branch already contains these changes',
    close: 'Close',
  },
  menus: {
    switchTo: (branch) => `Switch to ${branch}`,
    track: (branch) => `Create ${branch} here and switch to it`,
    branchHere: 'Create a branch here…',
    tagHere: 'Create a tag…',
    openElsewhere: 'Open in another folder…',
    rename: 'Rename…',
    delete: 'Delete',
    deleteTag: 'Delete the tag',
    pop: 'Take the changes back',
    apply: 'Apply and keep aside',
    dropStash: 'Delete the stash…',
    openFolder: 'Open this folder',
    removeFolder: 'Delete the folder…',
    detach: 'Switch to this commit, without a branch',
    merge: (branch, into) => `Merge ${branch} into ${into}`,
    fastForward: (branch, head) => `Move ${head} to where ${branch} is`,
    rebase: (branch, head) => `Start ${head} from ${branch}`,
    cherryPick: (head) => `Copy to ${head}`,
    revert: 'Create the opposite commit',
    reset: (head) => `Move ${head} back here, keep the changes`,
    resetHard: (head) => `Move ${head} back here, discard everything…`,
    ofCommit: 'Commit actions',
  },
  toolbar: {
    branch: 'Branch',
    branchHint: 'Create a branch from the commit you are working on',
    stash: 'Stash',
    stashHint: 'Put local changes aside',
  },
  paused: pausedEn,
  questions: questionsEn,
};
