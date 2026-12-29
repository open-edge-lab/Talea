import type {
  AppInfo,
  CommitDetails,
  ConnectedAccount,
  FileDifference,
  HistoryRow,
  References,
  Repository,
  WorkTreeStatus,
} from './generated/api';

/** Identificatore finto: la stessa cifra ripetuta, per riconoscerlo a colpo d'occhio. */
export function commitId(digit: string): string {
  return digit.repeat(40);
}

export const cleanStatus: WorkTreeStatus = {
  head: { kind: 'branch', name: 'main', commit: commitId('a') },
  upstream: null,
  stashCount: 0,
  paused: null,
  staged: [],
  unstaged: [],
  untracked: [],
  conflicted: [],
  resolved: [],
};

export const appInfo: AppInfo = {
  name: 'Talea',
  version: '0.1.0',
  git: { kind: 'available', version: '2.56.1', danger: null },
};

export const account: ConnectedAccount = {
  service: 'github',
  server: 'https://github.com',
  person: { login: 'giulia-ferri', name: 'Giulia Ferri', picture: null },
  state: 'valid',
};

export function workTree(path: string): Repository {
  const name = path.split('/').at(-1) ?? path;
  const gitDir = `${path}/.git`;
  return {
    id: path,
    name,
    layout: { kind: 'work_tree', workTree: path, gitDir, commonDir: gitDir },
  };
}

export function historyRow(digit: string, subject: string): HistoryRow {
  return {
    id: commitId(digit),
    kind: 'commit',
    subject,
    author: 'Test User',
    authorEmail: 'test@example.com',
    committedAt: 0,
    lane: 0,
    color: 0,
    edges: [],
  };
}

export const ROWS = [historyRow('a', 'Second commit'), historyRow('b', 'First commit')];

export const references: References = {
  head: { kind: 'branch', name: 'main', commit: commitId('a') },
  branches: [
    { name: 'main', commit: commitId('a'), upstream: 'origin/main' },
    { name: 'feature/one', commit: commitId('b'), upstream: null },
  ],
  remoteBranches: [{ remote: 'origin', name: 'main', commit: commitId('b') }],
  tags: [{ name: 'v1.0', commit: commitId('b') }],
  stashes: [],
  workTrees: [],
};

export function details(id: string): CommitDetails {
  const signature = { name: 'Test User', email: 'test@example.com', at: 0 };
  const isFirst = id === commitId('b');
  return {
    id,
    parents: isFirst === true ? [] : [commitId('b')],
    subject: isFirst === true ? 'First commit' : 'Second commit',
    body: '',
    author: signature,
    committer: signature,
  };
}

export const difference: Extract<FileDifference, { kind: 'text' }> = {
  kind: 'text',
  parts: [
    { kind: 'removed', lines: ['old line'] },
    { kind: 'added', lines: ['new line'] },
  ],
  oldEndsWithNewline: true,
  newEndsWithNewline: true,
  version: 'v1',
};
