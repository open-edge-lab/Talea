import type {
  AppInfo,
  CommitDetails,
  ErrorCode,
  FileDifference,
  HistoryRow,
  HistoryRows,
  References,
  Repository,
  RepositoryChange,
  WorkTreeStatus,
} from './generated/api';
import type {
  InputOf,
  OperationName,
  OutputOf,
  RawAnswer,
  RawListener,
  Transport,
} from './transport/transport';
import { transportOver } from './transport/transport';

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
    committedAt: 0,
    lane: 0,
    color: 0,
    edges: [],
  };
}

const ROWS = [historyRow('a', 'Second commit'), historyRow('b', 'First commit')];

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

function details(id: string): CommitDetails {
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

const difference: Extract<FileDifference, { kind: 'text' }> = {
  kind: 'text',
  parts: [
    { kind: 'removed', lines: ['old line'] },
    { kind: 'added', lines: ['new line'] },
  ],
  oldEndsWithNewline: true,
  newEndsWithNewline: true,
  version: 'v1',
};

type Answers = {
  readonly [N in OperationName]: (input: InputOf<N>) => OutputOf<N>;
};

/** Risposta di un'operazione riuscita. */
export const DONE = { kind: 'done', isWorkStashed: false, strayCommits: 0 } as const;

const PULLED = {
  kind: 'done',
  from: 'origin/main',
  received: 1,
  withdrawn: 0,
  isWorkStashed: false,
} as const;

const PUSHED = {
  kind: 'done',
  to: { remote: 'origin', name: 'main' },
  commits: 1,
  tags: 0,
} as const;

/** Repository con due commit, un branch in più, un remoto e un tag. */
const ANSWERS: Answers = {
  'app.info': () => appInfo,
  'repo.open': ({ path }) => workTree(path),
  'repo.recent': () => [],
  'repo.forget': () => null,
  'repo.programs': () => ({ isTrusted: false, usesFilters: false, programs: [] }),
  'repo.trust': () => null,
  'repo.distrust': () => null,
  'repo.status': () => cleanStatus,
  'refs.known': () => references,
  'refs.list': () => references,
  'refs.distances': () => [{ branch: 'main', ahead: 1, behind: 0 }],
  'history.rows': ({ from, count }): HistoryRows => ({
    revision: 1,
    rowCount: ROWS.length,
    isComplete: true,
    laneCount: 1,
    headRow: 0,
    rows: ROWS.slice(from, from + count),
  }),
  'history.locate': ({ commit }) => {
    const row = ROWS.findIndex(({ id }) => id === commit);
    return { revision: 1, row: row === -1 ? null : row };
  },
  'history.find': ({ query }) => ({
    revision: 1,
    rows: ROWS.flatMap(({ subject }, row) =>
      subject.toLowerCase().includes((query.text ?? '').toLowerCase()) ? [row] : [],
    ),
  }),
  'history.authors': () => ['Test User'],
  'history.colors': () => [{ branch: 'refs/heads/main', color: 0 }],
  'commands.read': ({ after }) => ({ revision: after, commands: [] }),
  'commit.show': ({ commit }) => details(commit),
  'commit.files': () => [{ path: 'src/main.rs', change: { kind: 'modified' } }],
  'commit.line_counts': () => [{ path: 'src/main.rs', lines: { added: 1, removed: 1 } }],
  'diff.commit': () => ({ ...difference, version: null }),
  'diff.staged': () => difference,
  'diff.unstaged': () => difference,
  'diff.conflicted': () => ({ ...difference, version: null }),
  'diff.untracked': () => difference,
  'stage.files': () => null,
  'unstage.files': () => null,
  'stage.lines': () => null,
  'unstage.lines': () => null,
  'discard.files': () => null,
  'discard.lines': () => null,
  'discard.all': () => null,
  'commit.create': () => ({ kind: 'created', commit: commitId('c') }),
  'commit.amend': () => ({ kind: 'created', commit: commitId('c') }),
  'commit.interrupt': () => null,
  'identity.read': () => ({ name: 'Test User', email: 'test@example.com' }),
  'identity.save': () => null,
  'branch.create': () => DONE,
  'branch.switch': () => DONE,
  'branch.track': () => DONE,
  'branch.rename': () => null,
  'branch.follow': () => null,
  'branch.delete': () => ({ kind: 'deleted' }),
  'branch.delete_unmerged': () => null,
  'head.detach': () => DONE,
  'tag.create': () => null,
  'tag.delete': () => null,
  'stash.push': () => null,
  'stash.apply': () => DONE,
  'stash.pop': () => DONE,
  'stash.drop': () => null,
  'merge.start': () => DONE,
  'merge.fast_forward': () => DONE,
  'rebase.start': () => DONE,
  'remote.list': () => ({
    remotes: [
      { name: 'origin', url: 'https://example.com/a.git', pushUrl: null, updatesBranches: false },
    ],
    current: 'origin',
  }),
  'remote.fetch': () => 'done',
  'push.branch': () => PUSHED,
  'push.publish': ({ remote, name }) => ({ ...PUSHED, to: { remote, name }, commits: null }),
  'push.overwrite': ({ remote, name }) => ({ ...PUSHED, to: { remote, name }, commits: null }),
  'push.read_overwritten': () => ({ kind: 'nothing_there' }),
  'push.read_deleted': () => ({
    commit: commitId('b'),
    onlyThere: { commits: [], total: 0 },
  }),
  'push.delete_branch': () => ({ kind: 'done' }),
  'push.tag': () => ({ kind: 'done', remote: 'origin' }),
  'push.delete_tag': () => ({ kind: 'done' }),
  'remote.add': () => null,
  'remote.rename': () => null,
  'remote.change_url': () => null,
  'remote.remove': () => null,
  'pull.start': () => PULLED,
  'pull.merge': () => PULLED,
  'pull.rebase': () => PULLED,
  'network.read': () => null,
  'network.answer': () => true,
  'network.interrupt': () => null,
  'commit.cherry_pick': () => DONE,
  'commit.revert': () => DONE,
  'branch.reset': () => null,
  'branch.reset_hard': () => null,
  'paused.continue': () => DONE,
  'paused.skip': () => DONE,
  'paused.abort': () => ({
    kind: 'done',
    isWorkStashed: false,
    isBranchBack: true,
    strayCommits: 0,
    areChoicesStashed: false,
  }),
  'conflict.choose': () => null,
  'conflict.resolve': () => null,
  'conflict.reopen': () => null,
  'conflict.open_editor': () => null,
  'editor.list': () => [],
  'editor.choose': () => null,
  'refs.relation': () => ({ ahead: 1, behind: 1 }),
  'history.published': () => 0,
  'worktree.add': () => null,
  'worktree.remove': () => null,
  'undo.last': () => ({
    change: { kind: 'commit', subject: 'New' },
    message: 'New',
    areChoicesStashed: false,
  }),
  'undo.next': () => null,
  'waiting.read': () => ({ returning: null, leftBehind: null }),
  'waiting.forget': () => null,
};

export interface TestEngine {
  readonly transport: Transport;
  /** Operazioni chiamate finora, in ordine. */
  readonly calls: readonly { readonly name: OperationName; readonly input: unknown }[];
  /** Annuncia una novità del repository a chi la segue. */
  readonly announce: (change: RepositoryChange) => void;
  /** Quanti stanno seguendo un repository. */
  readonly watchers: () => number;
  /** Cambia la risposta di un'operazione. */
  readonly answer: <N extends OperationName>(
    name: N,
    respond: (input: InputOf<N>) => OutputOf<N> | Promise<OutputOf<N>>,
  ) => void;
  /** Fa fallire un'operazione, subito o quando finisce `after`. */
  readonly refuse: (name: OperationName, code: ErrorCode, after?: Promise<void>) => void;
}

type Respond = (input: never) => Promise<RawAnswer>;

function succeedWith(respond: (input: never) => unknown): Respond {
  return async (input) => ({ succeeded: true, content: await respond(input) });
}

/** Motore finto: risponde subito, con contenuti che il test può sostituire. */
export function startEngine(): TestEngine {
  const answers = new Map<OperationName, Respond>(
    Object.entries(ANSWERS).map(([name, respond]) => [name as OperationName, succeedWith(respond)]),
  );
  const calls: { name: OperationName; input: unknown }[] = [];
  const listeners = new Set<RawListener>();
  const transport = transportOver({
    send: async (name, input): Promise<RawAnswer> => {
      calls.push({ name, input });
      const answer = await answers.get(name)?.(input as never);
      return answer ?? { succeeded: false, content: null };
    },
    listen: (_, listener, signal) =>
      new Promise((done) => {
        listeners.add(listener);
        signal.addEventListener('abort', () => {
          listeners.delete(listener);
          done({ succeeded: true, content: null });
        });
        listener.onStart();
      }),
  });
  return {
    transport,
    calls,
    announce: (change) => {
      for (const { onMessage } of listeners) {
        onMessage(change);
      }
    },
    watchers: () => listeners.size,
    answer: (name, respond) => {
      answers.set(name, succeedWith(respond));
    },
    refuse: (name, code, after) => {
      const error = { code, detail: '', requestId: 'a-1' };
      answers.set(name, async () => {
        await after;
        return { succeeded: false, content: error };
      });
    },
  };
}
