import type { ConflictMessages } from './messages';

export const conflictsEn: ConflictMessages = {
  title: 'Conflict editor',
  loading: 'Reading the two versions…',
  position: (current, count) => `Clash ${current} of ${count}`,
  previous: 'Previous clash',
  next: 'Next clash',
  previousHint: 'Previous clash (Alt+↑)',
  nextHint: 'Next clash (Alt+↓)',
  restart: 'Start over',
  restartHint: 'Takes away what you chose and wrote in this file',
  roles: {
    merge: { ours: 'your branch', theirs: 'the one you are merging' },
    rebase: { ours: 'where you start again from', theirs: 'your commits' },
    cherry_pick: { ours: 'your branch', theirs: 'the commit you are copying' },
    revert: { ours: 'your branch', theirs: 'without the commit you are reverting' },
    apply_patches: { ours: 'your branch', theirs: 'the patch' },
    work_return: { ours: 'from the remote', theirs: 'not in a commit yet' },
    stash: { ours: 'your branch', theirs: 'the changes you are taking back' },
  },
  takeAll: 'Take all',
  takeAllHint: 'Where the two versions do not clash, they are already joined',
  takeAllFrom: (name) => `Take all from ${name}`,
  take: 'Take these lines',
  takeRemoval: 'Remove these lines',
  takeNone: 'Keep neither',
  takeLine: 'Take only this line',
  leaveLine: 'Leave this line',
  before: 'As it was before',
  wasNothing: 'There was nothing here.',
  result: 'Result',
  resultHint: 'you can write in it',
  undecided: 'To decide: take the lines above, or write here',
  noLines: 'No lines: they are removed',
  resultOfClash: (number) => `Result of clash ${number}`,
  resultFrom: (line) => `Result from line ${line}`,
  left: (count) => {
    if (count === 0) {
      return 'Every clash is decided.';
    }
    return count === 1 ? 'One clash is still to decide.' : `${count} clashes are still to decide.`;
  },
  save: 'Save and mark as resolved',
  saving: 'Saving…',
  saveHint: 'Ctrl+Enter',
  writtenByHand:
    'This file already holds something written by hand. Saving here replaces it, and Undo brings it back.',
  resolvedByHand:
    'Already resolved with a text of yours. Saving here replaces it, and Undo brings it back.',
  alreadyResolved: (how) =>
    `Already resolved: ${how}. Saving here replaces it, and Undo brings it back.`,
  showFile: 'See the file as it is',
  gone: 'This file is no longer in conflict. What you chose and wrote here was not saved: copy it if you need it.',
  copyResult: 'Copy the result',
  copied: 'Copied',
  notCopied: 'The result could not be copied.',
  versionsChanged:
    'The versions of this file have changed: what you chose and wrote was for the ones of before.',
  unwritable: (characters) =>
    `This file is not in UTF-8, and its encoding does not have ${characters}. Write it another way to save.`,
  hiddenInResult: 'There are invisible characters here: the versions above show where.',
  hiddenInWritten:
    'What you wrote holds invisible characters, which change the order in which it is read.',
  onlyIn: (name) => `Changed on one side only: ${name}`,
  traits: {
    lf: 'LF line endings',
    crlf: 'CRLF line endings',
    mixed: 'LF and CRLF line endings',
    no_final_newline: 'no newline at the end',
    byte_order_mark: 'begins with a BOM',
  },
  mixedEndings: 'The result ends its lines in two ways.',
  onlyEnding: (ending) => `All ${ending}`,
  notEditable:
    'Some lines here end in an old way that cannot be edited: take them from a version, or use your editor.',
  whole: {
    binary: 'This is not a text file: choose one whole version.',
    too_large: 'This file is too large to be joined line by line: choose one whole version.',
    not_a_file: 'This is a link or another repository, not a file: choose one whole version.',
    pointer:
      'Git LFS keeps this file elsewhere, and here there are only a few lines that point to it: choose one whole version.',
    kept_whole:
      'The settings of this repository say not to join this file line by line: choose one whole version.',
  },
  removed: (by, other) => `${by} deleted this file, and ${other} changed it.`,
  removedByBoth: 'Both sides removed this file, or renamed it in two different ways.',
  fileOnlyIn: (name) => `This file is only in ${name}.`,
  chooseAgain: (how) => `Already resolved: ${how}. You can still change your mind.`,
  wholeWrittenByHand:
    'The file already holds something written by hand. Choosing a version replaces it, and Undo brings it back.',
  keepFile: 'Keep the changed file',
  keepIt: 'Keep it',
  deleteFile: 'Delete it',
};
