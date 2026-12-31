import type { ErrorMessages } from './messages';

export const errorsEn: ErrorMessages = {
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
  work_tree_elsewhere:
    'This repository says that its files are in another folder (core.worktree). Talea does not open it, because it could change files that have nothing to do with it.',
  git_folder_exposed:
    'In this repository the data of Git can also be reached with a name other than “.git”, which a file of the project can have. Switching branch would be enough to start a program nobody has seen, so Talea does not open it. If you received it from somebody, clone it again.',
  remote_branches_elsewhere:
    'In this repository something among the remote branches leads to other references, so connecting would change your own branches too. Nothing was done. If you received it from somebody, clone it again.',
  remotes_overlap:
    'Two remotes keep their branches in the same place, like “team” and “team/fork”, so nobody could tell whose they are. Nothing was done. Rename one of them, then try again.',
  repository_not_watchable: 'Changes in this folder cannot be noticed automatically: use Refresh.',
  repository_busy:
    'Another program is using the repository. If none is, a Git command was interrupted and left the file index.lock behind.',
  files_changed: 'The files have changed in the meantime, so nothing was modified. Try again.',
  programs_not_trusted:
    'This repository runs programs of its own, and you have not trusted it yet.',
  programs_changed:
    'Meanwhile the repository changed its programs. Read them again above before deciding.',
  settings_would_change:
    'This repository keeps some git settings among its files, and the operation would change them half way, before you can see them. If the changes are yours, commit them and try again; otherwise run it from the terminal.',
  change_interrupted: 'The operation was interrupted.',
  file_not_writable:
    'A file could not be changed. It may be open in another program, or you may not have permission to write it.',
  file_obstructed:
    'A folder is in the place of a file to restore, or the other way round. Move it or delete it, then try again.',
  lines_not_selectable:
    'The lines of this file cannot be chosen one by one, because Git converts it or it has no lines. Use the whole file.',
  identity_unknown: 'Creating a commit needs your name and email.',
  signing_failed:
    'The commit was not signed, so it was not created. Check signing in your Git configuration.',
  name_taken: 'This name already exists, or another name leaves no room for it.',
  name_not_allowed: 'On this computer a branch or a tag cannot have this name. Choose another one.',
  branch_in_use: 'This branch is checked out in a work tree.',
  files_in_the_way:
    'Some files ignored by Git would be overwritten, so nothing was changed. Move them and try again.',
  hidden_changes_in_the_way:
    'Some files whose changes you hid from Git (skip-worktree or assume-unchanged) would be overwritten, so nothing was changed. Copy them elsewhere or show them to Git again, then try again.',
  local_changes_stashed:
    'The operation did not succeed, and the local changes it had set aside could not be put back: you will find them in Stashes, complete.',
  local_changes_trashed:
    'Meanwhile somebody saved some files or created a commit, so I stopped. What is there now stays; the earlier changes that could not go back to their place are in the trash, or beside the files if the trash does not accept them.',
  folder_not_empty: 'The folder already exists and is not empty.',
  work_tree_has_changes: 'The folder contains changes that are not in any commit.',
  operation_paused: 'An operation is paused: complete it or abandon it before going on.',
  nothing_to_undo: 'There is nothing to undo.',
  editor_unknown: 'There is no known editor to open the file with.',
  editor_not_started: 'The editor did not open. Check the one chosen in Git (core.editor).',
  nothing_paused: 'There is no paused operation.',
  conflicts_left: 'Some files are still in conflict: choose a version for each of them first.',
  conflict_markers_left:
    'The file still contains the marks Git uses to show both versions (<<<<<<< and >>>>>>>). Remove them and try again.',
  character_not_allowed:
    'This file is not in UTF-8, and one of the characters you wrote does not exist in its encoding. Replace it and try again.',
  merge_not_started:
    'This merge contains nothing from the other branch: completing it would discard its changes. Abandon it and try again or, if that is what you want, complete it in the terminal.',
  operation_half_abandoned:
    'Talea was closed while you were abandoning this operation, and some of its files are already gone: completing it would lose them. Abandon it again. What you wrote stays.',
  cannot_fast_forward: 'The two branches have moved on separately: a merge or a rebase is needed.',
  no_commits: 'The current branch has no commits yet.',
  nothing_to_stash: 'There are no changes to put aside.',
  undo_blocked:
    'Going back would lose local changes. Commit them, put them aside or move the files elsewhere, then try again.',
  undo_not_possible:
    'This cannot be undone: the repository has changed since then, and work could be lost.',
  not_on_branch:
    'You are on a commit without a branch: pulling and pushing need one. Switch to a branch, or create one here.',
  no_upstream: 'This branch is not in the remote yet: there is nothing to receive.',
  remote_branch_missing:
    'The branch you receive is no longer in the remote: somebody may have deleted or renamed it.',
  branches_confused:
    'The remote has another branch that this computer cannot tell from the one you follow: usually only the capital letters differ. Rename one of them in the remote, then try again.',
  remote_unknown: 'This repository is not connected to a remote, or the one indicated is gone.',
  remote_unreachable: 'The server does not answer, or the connection dropped.',
  remote_not_found:
    'The server cannot find this repository. Check the address of the remote, and whether you may see it.',
  access_denied:
    'The server does not recognize you, or you do not have permission. Check your username, password and SSH key.',
  server_not_trusted:
    'The identity of the server cannot be verified: its certificate, or its SSH key, is not the expected one.',
  service_unreachable: 'The service does not answer, or the connection dropped.',
  service_answer_invalid:
    'The service answered in a way that Talea does not understand. If your network asks you to sign in, open a page in the browser and try again.',
  service_refused: 'The service refused to do it: the reason is in the details.',
  sign_in_not_available:
    'This version of Talea cannot sign in to this service with a code. You can connect with a personal token.',
  account_not_connected:
    'No account is connected for this server. You can connect one from the button at the top right.',
  account_not_accepted:
    'The service does not accept this account any more: the permission expired, or was removed. Connect it again.',
  account_not_allowed: 'This account does not have permission to do it.',
  keychain_unavailable:
    'The keychain of this computer does not answer, and the permission is still there. Unlock it and try again.',
  organization_not_approved:
    'The organization has not approved Talea yet. Whoever manages it can do so on GitHub. Or you can connect with a personal token.',
  project_not_found: 'The project does not exist, or this account cannot see it.',
  change_request_changed:
    'More commits have arrived in the meantime: look at them, then try again.',
  change_request_not_mergeable:
    'The service does not allow it to be merged for now: the reason is in the details.',
  too_many_requests: 'Too many requests in a short time. Try again in a few minutes.',
  browser_not_opened: 'The browser could not be opened.',
  settings_not_saved: 'Talea could not save its settings.',
  operation_unknown: 'This feature is not available in the current version.',
  operation_input_invalid: 'The request is not valid.',
  session_required: 'Your session has expired.',
  login_code_invalid: 'The sign-in link has expired or was already used.',
  request_rejected: 'The request was refused for security reasons.',
  internal: 'An internal error occurred. The details are in the logs.',
};
