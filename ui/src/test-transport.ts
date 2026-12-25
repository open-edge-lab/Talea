import type { AppInfo, Repository, WorkTreeStatus } from './generated/api';
import type { RawAnswer, Transport } from './transport/transport';
import { transportOver } from './transport/transport';

export const cleanStatus: WorkTreeStatus = {
  head: { kind: 'branch', name: 'main', commit: 'a'.repeat(40) },
  upstream: null,
  stashCount: 0,
  staged: [],
  unstaged: [],
  untracked: [],
  conflicted: [],
};

export const appInfo: AppInfo = {
  name: 'Talea',
  version: '0.1.0',
  git: { kind: 'available', version: '2.56.1', hasUnsafeClone: false },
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

/** Motore finto: risponde a ogni operazione con il contenuto indicato dal test. */
export function fakeTransport(answers: Readonly<Record<string, unknown>>): Transport {
  return transportOver(async (name): Promise<RawAnswer> => {
    const content = answers[name];
    if (content === undefined) {
      throw new Error(`The test has no answer for ${name}`);
    }
    return { succeeded: true, content };
  });
}
