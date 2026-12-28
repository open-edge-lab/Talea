import { describe, expect, it } from 'vitest';
import type { PausedOperation, References, WorkTreeStatus } from '../generated/api';
import { commitId } from '../test-samples';
import { sidesOf } from './sides';

const words = {
  stash: 'stash',
  opposite: 'opposite',
  patch: 'patch',
  commit: 'commit',
  mine: 'mine',
  arrived: 'arrived',
};
const [a, b, c] = [commitId('a'), commitId('b'), commitId('c')];
const references: References = {
  head: { kind: 'branch', name: 'main', commit: a },
  branches: [{ name: 'main', commit: a, upstream: null }],
  remoteBranches: [{ remote: 'origin', name: 'far', commit: b }],
  tags: [],
  stashes: [],
  workTrees: [],
};

function status(paused: PausedOperation | null): WorkTreeStatus {
  return {
    head: { kind: 'branch', name: 'main', commit: a },
    upstream: null,
    stashCount: 0,
    paused,
    staged: [],
    unstaged: [],
    untracked: [],
    conflicted: [],
    resolved: [],
  };
}

describe('names of the two versions', () => {
  it('are those the user knows', () => {
    const sides = (paused: PausedOperation | null) => sidesOf(status(paused), references, words);
    expect(sides({ kind: 'merge', from: 'topic', commit: c })).toEqual({
      ours: 'main',
      theirs: 'topic',
    });
    // Dopo un pull tornano le modifiche locali: "nostro" per git è ciò che c'era già, cioè quello che è arrivato.
    expect(sides({ kind: 'work_return', stash: c })).toEqual({ ours: 'arrived', theirs: 'mine' });
    expect(sides({ kind: 'merge', from: null, commit: c })).toEqual({
      ours: 'main',
      theirs: 'ccccccc',
    });
    // In un rebase "nostro" è il branch su cui si riparte.
    const rebase = { kind: 'rebase', branch: 'topic', onto: b, commit: c } as const;
    expect(sides({ ...rebase, step: 1, total: 2 })).toEqual({
      ours: 'origin/far',
      theirs: 'topic',
    });
    expect(sides({ kind: 'revert', commit: c, remaining: 0 }).theirs).toBe('opposite');
    expect(sides(null).theirs).toBe('stash');
  });
});
