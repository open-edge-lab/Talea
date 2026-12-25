import { describe, expect, it } from 'vitest';
import type { References } from '../generated/api';
import { labelsByCommit } from './labels';

const references: References = {
  head: { kind: 'branch', name: 'main', commit: 'a' },
  branches: [
    { name: 'feature', commit: 'a', upstream: null },
    { name: 'main', commit: 'a', upstream: 'origin/main' },
    { name: 'old', commit: 'b', upstream: 'origin/old' },
  ],
  remoteBranches: [
    { remote: 'origin', name: 'main', commit: 'a' },
    { remote: 'origin', name: 'old', commit: 'c' },
  ],
  tags: [{ name: 'v1', commit: 'a' }],
  stashes: [],
  workTrees: [],
};

function names(isVisible: (reference: string) => boolean) {
  const labels = labelsByCommit(references, isVisible);
  return Object.fromEntries(
    [...labels].map(([commit, list]) => [
      commit,
      list.map(
        ({ kind, name, isAlsoRemote }) => `${kind} ${name}${isAlsoRemote ? ' + remote' : ''}`,
      ),
    ]),
  );
}

describe('graph labels', () => {
  it('starts from the current branch and joins a remote at the same point', () => {
    expect(names(() => true)).toEqual({
      a: ['local main + remote', 'local feature', 'tag v1'],
      b: ['local old'],
      c: ['remote old'],
    });
  });

  it('leaves out hidden branches', () => {
    expect(names((reference) => reference !== 'refs/heads/main')).toEqual({
      a: ['local feature', 'remote main', 'tag v1'],
      b: ['local old'],
      c: ['remote old'],
    });
  });
});
