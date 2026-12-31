import type { PausedMessages } from './paused-messages';

/** Una serie, iniziata dal terminale, prosegue con gli altri commit. */
function others(remaining: number): string {
  return remaining === 0 ? '' : `, ${remaining} more to go`;
}

export const pausedEn: PausedMessages = {
  title: (paused) => {
    switch (paused.kind) {
      case 'merge':
        return 'Merge paused.';
      case 'rebase':
        return `Rebase paused, commit ${paused.step} of ${paused.total}.`;
      case 'cherry_pick':
        return `Copy of a commit paused${others(paused.remaining)}.`;
      case 'revert':
        return `Opposite commit paused${others(paused.remaining)}.`;
      case 'apply_patches':
        return 'Patches paused.';
      case 'work_return':
        return 'Pull complete.';
    }
  },
  heading: (paused, { ours, theirs }) => {
    switch (paused) {
      case 'merge':
      case 'cherry_pick':
        return `${theirs} into ${ours}`;
      case 'rebase':
        return `${theirs} onto ${ours}`;
      case 'revert':
      case 'apply_patches':
        return null;
      case 'work_return':
        return 'Your changes and those received';
    }
  },
  conflicts: 'The changes taken back are in conflict.',
  left: (count) => {
    if (count === 0) {
      return 'The conflicts are resolved.';
    }
    return count === 1 ? 'One file is still in conflict.' : `${count} files are still in conflict.`;
  },
  continue: {
    merge: 'Complete the merge',
    rebase: 'Continue the rebase',
    cherry_pick: 'Complete the copy',
    revert: 'Create the commit',
    apply_patches: 'Continue',
    work_return: 'Done',
  },
  abandon: {
    merge: 'Abandon the merge',
    rebase: 'Abandon the rebase',
    cherry_pick: 'Abandon the copy',
    revert: 'Abandon',
    apply_patches: 'Abandon',
    work_return: 'Undo the pull',
  },
  skip: 'Skip this commit',
  running: 'In progress…',
  hint: 'Open a file to choose line by line, or keep one version here. The parts without conflicts are already in place, and stay there.',
  list: 'In conflict',
  toResolve: (count) => `${count} to resolve`,
  allResolved: 'resolved',
  unsavedDraft: 'Unsaved draft',
  about: {
    both_modified: () => 'changed by both',
    both_added: () => 'added by both',
    both_deleted: () => 'deleted by both, or renamed in two different ways',
    added_by_us: ({ ours }) => `added in ${ours}`,
    added_by_them: ({ theirs }) => `added in ${theirs}`,
    deleted_by_us: ({ ours }) => `deleted in ${ours}`,
    deleted_by_them: ({ theirs }) => `deleted in ${theirs}`,
  },
  resolution: (resolution, sides) =>
    resolution === 'edited' ? 'resolved by hand' : `version of ${sides[resolution]}`,
  keep: 'Keep',
  keepVersion: (side) => `Keep the version of ${side}`,
  edit: 'Editor…',
  resolve: 'Mark as resolved',
  sides: {
    stash: 'stash',
    opposite: 'opposite commit',
    patch: 'patch',
    commit: 'incoming commit',
    mine: 'yours',
    arrived: 'received',
  },
  workWaiting: 'The changes you had not committed are set aside, and come back at the end.',
  workReturn: {
    left: (count) => {
      if (count === 0) {
        return 'You have chosen how to combine your changes.';
      }
      return count === 1
        ? 'A file you were editing has changed in the remote too, on the same lines.'
        : `${count} files you were editing have changed in the remote too, on the same lines.`;
    },
    about: {
      both_modified: 'changed by you and in the remote',
      both_added: 'added by you and in the remote',
      both_deleted: 'deleted by you and in the remote, or renamed in two different ways',
      added_by_us: 'added in the remote',
      added_by_them: 'added by you',
      deleted_by_us: 'deleted in the remote',
      deleted_by_them: 'deleted by you',
    },
    resolution: {
      ours: 'kept the received ones',
      theirs: 'kept yours',
      edited: 'resolved by hand',
    },
    keepVersion: {
      ours: 'Keep the received changes',
      theirs: 'Keep your changes',
    },
  },
  leftBehind: {
    explanation:
      'Talea set your local changes aside and has not put them back yet. They are safe in a stash.',
    takeBack: 'Take them back',
    leave: 'Leave them in the stash',
  },
};
