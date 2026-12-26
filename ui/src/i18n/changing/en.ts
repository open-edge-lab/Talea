import type { UndoLabel } from '../../generated/api';
import type { ChangingMessages } from './messages';

/** Completa la frase "Undo: …". */
function nameOf(change: UndoLabel): string {
  switch (change.kind) {
    case 'commit':
      return `commit “${change.subject}”`;
    case 'amend':
      return 'change to the last commit';
    case 'discard':
      return change.files === 1
        ? 'changes discarded in one file'
        : `changes discarded in ${change.files} files`;
    case 'discard_lines':
      return change.lines === 1 ? 'discarded line' : `${change.lines} discarded lines`;
  }
}

function describeDone(change: UndoLabel): string {
  switch (change.kind) {
    case 'commit':
      return 'Commit created';
    case 'amend':
      return 'Last commit changed';
    case 'discard':
    case 'discard_lines':
      return 'Changes discarded';
  }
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
    next: (change) => `Undo: ${nameOf(change)}`,
  },
  notices: {
    done: describeDone,
    undone: (change) => `Undone: ${nameOf(change)}`,
    interrupted: 'Commit stopped: nothing changed',
    close: 'Close',
  },
  questions: {
    recoverable: 'You can go back with Undo for as long as Talea stays open.',
    discard: {
      title: (files, first) =>
        files === 1 ? `Discard the changes to ${first}?` : `Discard the changes to ${files} files?`,
      changed: 'The content goes back to the staged one or, if there is none, to the last commit.',
      added: 'It has never been in a commit, so it will go to the trash.',
      mixed:
        'The content goes back to the previous one. Files never committed will go to the trash.',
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
      title: 'This repository runs programs of its own',
      explanation: 'So far Talea has only read it. When changing it, Git may also run these:',
      areChanged: 'They have changed in the meantime: check them again before deciding.',
      hint: 'You will be asked only once, and again if the programs change.',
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
  },
};
