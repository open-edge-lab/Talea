import { accountsEn } from './accounts/en';
import { createBytes } from './bytes';
import { changingEn } from './changing/en';
import { cloningEn } from './cloning/en';
import { conflictsEn } from './conflicts/en';
import { createDates } from './dates';
import { errorsEn } from './errors/en';
import { logEn } from './log/en';
import type { Messages } from './messages';
import { remotesEn } from './remotes/en';
import { requestsEn } from './requests/en';
import { sendingEn } from './sending/en';

const integers = new Intl.NumberFormat('en');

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
    danger: {
      opening: (version) =>
        `With Git ${version}, opening a repository prepared by someone else can be enough to run code of their choice. Update Git before opening repositories you do not trust.`,
      cloning: (version) =>
        `Git ${version} has known flaws when cloning malicious repositories. Update it: they are fixed since version 2.56.1.`,
    },
  },
  open: {
    label: 'Repository folder',
    placeholder: 'Full path of the folder',
    submit: 'Open',
    chooseFolder: 'Choose folder…',
    opening: 'Opening…',
  },
  recent: {
    title: 'Recently opened',
    forget: 'Remove from the list',
  },
  hiddenCharacter: 'Character that is usually invisible: it can hide what the text really says.',
  crash: {
    title: 'This screen cannot be shown',
    explanation: 'Talea stopped at something it did not expect. Your files were not touched.',
    restart: 'Start again',
  },
  trust: {
    sleepingFilters:
      'Some files go through a filter, a program that Git runs to convert them. It stays off until you trust this repository, and meanwhile files can look modified even when they are not.',
    onlyYourPrograms:
      'If you trust it, Git will only run programs already set up on this computer: the repository has not chosen any other.',
    trust: 'I trust this repository',
    trusted: 'You trust this repository: its programs can run.',
    distrust: 'Stop trusting it',
  },
  toolbar: {
    toggleReferences: 'Show or hide the references',
    openAnother: 'Open another repository',
    goToHead: 'Go to the commit you are working on',
    refresh: 'Refresh',
  },
  settings: {
    title: 'Settings',
    language: 'Language',
    appearance: 'Appearance',
    appearances: { system: 'Like the system', light: 'Light', dark: 'Dark' },
    close: 'Close',
  },
  head: {
    detached: (commit) => `Commit ${commit}, no branch`,
    unborn: (branch) => `${branch}, no commits yet`,
  },
  graph: {
    title: 'Commit history',
    columns: {
      references: 'Branches, tags',
      graph: 'Graph',
      message: 'Message',
      author: 'Author',
      date: 'Date',
    },
    labelKinds: { local: 'Branch', remote: 'Remote branch', tag: 'Tag' },
    changes: (files) =>
      files === 0
        ? 'No local changes'
        : `Local changes: ${files === 1 ? '1 file' : `${files} files`}`,
    noCommits: 'This repository has no commits yet.',
    noMatches: 'No commit matches the search.',
  },
  references: {
    title: 'References',
    find: 'Find a branch or a tag',
    sections: {
      branches: 'Local branches',
      remotes: 'Remotes',
      workTrees: 'Worktrees',
      stashes: 'Stashes',
      tags: 'Tags',
    },
    found: (found, total) => `${found} of ${total}`,
    isolate: 'Show only this branch',
    showAll: 'Show all branches again',
    hide: 'Hide from the graph',
    show: 'Show in the graph again',
    distance: (ahead, behind) =>
      `Compared to the remote branch: ${ahead} commits ahead, ${behind} behind`,
  },
  search: {
    label: 'Search the history',
    placeholder: 'Search by message, author or SHA',
    filters: 'Filters',
    author: 'Author',
    anyAuthor: 'Anyone',
    period: 'Period',
    anyPeriod: 'All time',
    lastDays: (days) => (days === 365 ? 'Last year' : `Last ${days} days`),
    path: 'File or folder',
    searching: 'Searching…',
    matches: (count) =>
      count === 0
        ? 'No commits found'
        : count === 1
          ? '1 commit found'
          : `${integers.format(count)} commits found`,
    previous: 'Previous result',
    next: 'Next result',
    display: 'How to show the results',
    highlight: 'Highlight',
    onlyMatches: 'Show only these',
    only: (branch) => `Only ${branch}`,
    hiddenBranches: (count) =>
      count === 1 ? '1 hidden branch' : `${integers.format(count)} hidden branches`,
    clear: 'Clear search',
  },
  details: {
    title: 'Details',
    loading: 'Reading…',
    author: 'Author',
    committer: 'Committed by',
    date: 'Date',
    copyId: 'Copy the full SHA',
    copied: 'SHA copied',
    copyFailed: 'The SHA could not be copied',
    parents: (count) => (count > 1 ? 'Parents' : 'Parent'),
    noParents: 'None, this is the first commit',
    stashedOn: 'Created on',
    changedFiles: (count) => (count === 1 ? 'Changed file' : 'Changed files'),
    noFiles: 'This commit does not change any file.',
    localChanges: 'Local changes',
    clean: 'No changes: the folder matches the last commit.',
  },
  sections: {
    conflicted: 'Conflicted',
    staged: 'Staged',
    unstaged: 'Unstaged',
  },
  changes: {
    added: 'Added',
    modified: 'Modified',
    deleted: 'Deleted',
    type_changed: 'Type changed',
    renamed: 'Renamed',
    copied: 'Copied',
    untracked: 'New',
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
  renamedFrom: (path) => `from ${path}`,
  changing: changingEn,
  log: logEn,
  accounts: accountsEn,
  remotes: remotesEn,
  requests: requestsEn,
  cloning: cloningEn,
  closing: {
    title: 'Close Talea?',
    explanation:
      'In a conflict you chose or wrote something that you have not saved. Closing loses it.',
    yes: 'Close',
    no: 'Back to Talea',
  },
  conflictEditor: conflictsEn,
  sending: sendingEn,
  difference: {
    title: 'Differences',
    back: 'Back to the graph',
    fileHistory: 'File history',
    fileHistoryHint: 'Show only the commits that changed this file',
    display: 'How to show the differences',
    unified: 'Unified',
    sideBySide: 'Side by side',
    loading: 'Reading the differences…',
    binary: 'Binary file: there are no lines to compare.',
    tooLarge: 'This file is too large to show its differences.',
    sameContent: 'The content is the same: only the name or the permissions are different.',
    sameAsLast: 'For now the file is the same as in the last commit.',
    expand: (lines) =>
      lines === 1 ? 'Show 1 unchanged line' : `Show ${integers.format(lines)} unchanged lines`,
    noFinalNewline: 'No newline at the end of the file',
  },
  footer: {
    reading: (commits) => `Reading the history: ${commits} commits`,
    commits: (commits) => `${commits} commits`,
    move: 'move',
    open: 'open the first file',
    back: 'go back',
    search: 'search',
    nextClash: 'next clash',
    save: 'save',
  },
  failures: {
    unreachable: 'The Talea service is not responding. Check that it is running and try again.',
    unexpected_answer:
      'The service gave an unexpected answer. If Talea was updated, reload the page.',
  },
  errors: errorsEn,
  technicalDetails: 'Technical details',
  requestId: (id) => `Request ${id}`,
  // Con il giorno prima del mese una data non cambia significato da un paese all'altro.
  dates: createDates('en-GB', { today: 'today', yesterday: 'yesterday' }),
  number: integers.format,
  bytes: createBytes('en'),
};
