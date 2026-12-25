import type { Messages } from './messages';

export const en: Messages = {
  tagline: 'Lightweight Git client',
  connecting: 'Connecting…',
  signedOut: {
    title: 'A new sign-in link is needed',
    instructions: (command) =>
      `Run ${command} in the terminal: it opens this page with a link that works only once.`,
  },
  git: {
    version: (version) => `Git ${version}`,
    unsafeClone: (version) =>
      `Git ${version} has a critical vulnerability when cloning malicious repositories. Update it to 2.45.1 or later.`,
  },
  open: {
    label: 'Repository folder',
    placeholder: 'Full path of the folder',
    submit: 'Open',
    chooseFolder: 'Choose folder…',
    opening: 'Opening…',
  },
  status: {
    refresh: 'Refresh',
    loading: 'Reading status…',
    clean: 'No changes: the folder matches the last commit.',
    detached: (commit) => `Commit ${commit}, no branch`,
    unborn: (branch) => `${branch}, no commits yet`,
    tracked: (upstream, ahead, behind) =>
      ahead === 0 && behind === 0
        ? `Up to date with ${upstream}`
        : `${upstream}: ${ahead} ahead, ${behind} behind`,
    gone: (upstream) => `${upstream} no longer exists among the remote branches`,
    stashes: (count) => (count === 1 ? '1 stash' : `${count} stashes`),
    renamedFrom: (path) => `from ${path}`,
    untrackedFile: 'New',
    bare: 'This repository has no working folder: there are no files to show.',
  },
  sections: {
    conflicted: 'Conflicted',
    staged: 'Staged',
    unstaged: 'Unstaged',
    untracked: 'Untracked',
  },
  changes: {
    added: 'Added',
    modified: 'Modified',
    deleted: 'Deleted',
    type_changed: 'Type changed',
    renamed: 'Renamed',
    copied: 'Copied',
  },
  conflicts: {
    both_modified: 'Modified by both',
    both_added: 'Added by both',
    both_deleted: 'Deleted by both',
    added_by_us: 'Added by us',
    added_by_them: 'Added by them',
    deleted_by_us: 'Deleted by us',
    deleted_by_them: 'Deleted by them',
  },
  failures: {
    unreachable: 'The Talea service is not responding. Check that it is running and try again.',
    unexpected_answer:
      'The service gave an unexpected answer. If Talea was updated, reload the page.',
  },
  errors: {
    git_not_found: 'Git is not installed or was not found. Install it and try again.',
    git_version_unsupported: 'This version of Git is too old. Update it and try again.',
    git_command_failed: 'Git reported an error.',
    git_timed_out: 'Git took too long and was stopped.',
    git_output_invalid: 'Git gave an answer that Talea cannot read.',
    path_not_found: 'The folder does not exist or the path is not complete.',
    repository_not_found: 'There is no Git repository in this folder.',
    repository_not_open: 'The repository is no longer open. Open it again.',
    repository_not_trusted: 'The folder belongs to another user and Git does not trust it.',
    repository_outside_allowed_roots:
      'The folder is outside the allowed ones. Restart talea serve and add it with --root.',
    repository_without_work_tree: 'This repository has no working folder.',
    operation_unknown: 'This feature is not available in the current version.',
    operation_input_invalid: 'The request is not valid.',
    session_required: 'Your session has expired.',
    login_code_invalid: 'The sign-in link has expired or was already used.',
    request_rejected: 'The request was refused for security reasons.',
    internal: 'An internal error occurred. The details are in the logs.',
  },
  technicalDetails: 'Technical details',
  requestId: (id) => `Request ${id}`,
};
