import type { PausedMessages } from './paused-messages';

export const pausedEn: PausedMessages = {
  title: (paused) => {
    switch (paused.kind) {
      case 'merge':
        return 'Merge paused.';
      case 'rebase':
        return `Rebase paused, commit ${paused.step} of ${paused.total}.`;
      case 'cherry_pick':
        return 'Copy of a commit paused.';
      case 'revert':
        return 'Opposite commit paused.';
      case 'apply_patches':
        return 'Patches paused.';
    }
  },
  heading: (paused, { ours, theirs }) => {
    switch (paused) {
      case 'merge':
      case 'cherry_pick':
        return `${theirs} into ${ours}`;
      case 'rebase':
        return `${theirs} from ${ours}`;
      case 'revert':
      case 'apply_patches':
        return null;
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
  },
  abandon: {
    merge: 'Abandon the merge',
    rebase: 'Abandon the rebase',
    cherry_pick: 'Abandon the copy',
    revert: 'Abandon',
    apply_patches: 'Abandon',
  },
  skip: 'Skip this commit',
  running: 'In progress…',
  hint: 'Choose a version for each file, or change it in your editor. The parts without conflicts are already in place.',
  list: 'In conflict',
  toResolve: (count) => `${count} to resolve`,
  allResolved: 'resolved',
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
  edit: 'In the editor…',
  resolve: 'Mark as resolved',
  sides: {
    stash: 'stash',
    opposite: 'opposite commit',
    patch: 'patch',
    commit: 'incoming commit',
  },
};
