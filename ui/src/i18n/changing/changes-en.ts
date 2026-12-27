import type { UndoLabel } from '../../generated/api';

/** Completa la frase "Undo: …". */
export function nameOfChange(change: UndoLabel): string {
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
    case 'branch_created':
      return `creation of branch ${change.name}`;
    case 'switched':
      return `switch to ${change.to}`;
    case 'branch_renamed':
      return `new name of branch ${change.to}`;
    case 'branch_deleted':
      return `deletion of branch ${change.name}`;
    case 'tag_created':
      return `creation of tag ${change.name}`;
    case 'tag_deleted':
      return `deletion of tag ${change.name}`;
    case 'stashed':
      return 'changes put aside';
    case 'stash_applied':
    case 'stash_popped':
      return 'changes taken back from the stash';
    case 'stash_dropped':
      return 'deletion of the stash';
    case 'work_tree_added':
      return `folder ${change.folder}`;
    case 'work_tree_removed':
      return `deletion of folder ${change.folder}`;
    case 'merged':
      return `merge of ${change.from}`;
    case 'fast_forwarded':
      return `fast-forward to ${change.to}`;
    case 'pulled':
      return `pull from ${change.from}`;
    case 'rebased':
      return `rebase onto ${change.onto}`;
    case 'cherry_picked':
      return `copy of “${change.subject}”`;
    case 'reverted':
      return `opposite of “${change.subject}”`;
    case 'reset':
      return `return to ${change.to}`;
    case 'remote_added':
      return `remote ${change.name} added`;
    case 'remote_renamed':
      return `new name of the remote ${change.to}`;
    case 'remote_moved':
      return `new address of ${change.name}`;
    case 'remote_removed':
      return `removal of the remote ${change.name}`;
    case 'followed':
      return `remote branch that ${change.name} follows`;
    case 'conflict_resolved':
      return `choice for ${change.path}`;
    case 'conflict_reopened':
      return `second thoughts on ${change.path}`;
  }
}

export function describeDone(change: UndoLabel): string {
  switch (change.kind) {
    case 'commit':
      return 'Commit created';
    case 'amend':
      return 'Last commit changed';
    case 'discard':
    case 'discard_lines':
      return 'Changes discarded';
    case 'branch_created':
      return `Branch ${change.name} created`;
    case 'switched':
      return `You are now on ${change.to}`;
    case 'branch_renamed':
      return `The branch is now called ${change.to}`;
    case 'branch_deleted':
      return `Branch ${change.name} deleted`;
    case 'tag_created':
      return `Tag ${change.name} created`;
    case 'tag_deleted':
      return `Tag ${change.name} deleted`;
    case 'stashed':
      return 'Changes put aside: you will find them in Stashes';
    case 'stash_applied':
    case 'stash_popped':
      return 'Changes taken back';
    case 'stash_dropped':
      return 'Stash deleted';
    case 'work_tree_added':
      return 'Branch opened in another folder';
    case 'work_tree_removed':
      return 'Folder deleted';
    case 'merged':
      return `${change.from} merged`;
    case 'fast_forwarded':
      return `The branch now reaches ${change.to}`;
    case 'pulled':
      return `Pull from ${change.from}`;
    case 'rebased':
      return `The branch now starts from ${change.onto}`;
    case 'cherry_picked':
      return 'Commit copied';
    case 'reverted':
      return 'Created a commit that removes those changes';
    case 'reset':
      return `The branch is back at ${change.to}`;
    case 'remote_added':
      return `Remote ${change.name} added`;
    case 'remote_renamed':
      return `The remote is now called ${change.to}`;
    case 'remote_moved':
      return `Address of ${change.name} changed`;
    case 'remote_removed':
      return `Remote ${change.name} removed from this repository`;
    case 'followed':
      return `The remote branch that ${change.name} follows has changed`;
    case 'conflict_resolved':
      return `Conflict resolved in ${change.path}`;
    case 'conflict_reopened':
      return `In conflict again: ${change.path}`;
  }
}
