import { describe, expect, it } from 'vitest';
import type { References } from '../generated/api';
import { type PanelRow, panelRows, type Remotes } from './rows';

const commit = 'a'.repeat(40);
const references: References = {
  head: { kind: 'branch', name: 'feature/graph', commit },
  branches: [
    { name: 'feature/graph', commit, upstream: 'origin/feature/graph' },
    { name: 'main', commit, upstream: null },
  ],
  remoteBranches: [{ remote: 'origin', name: 'main', commit }],
  tags: [{ name: 'v1.0', commit }],
  stashes: [{ commit, base: commit, message: 'On main: later', createdAt: 0 }],
  workTrees: [],
};
const remotes: Remotes = {
  remotes: [
    { name: 'empty', url: 'https://example.com/a.git', sendsTo: [], updatesBranches: false },
    { name: 'origin', url: '../a.git', sendsTo: ['../a.git'], updatesBranches: false },
  ],
  leftOut: [
    { remote: 'origin', name: 'Main', isTag: false, why: { kind: 'same_file', other: 'main' } },
  ],
};
const distances = new Map([['feature/graph', { branch: 'feature/graph', ahead: 2, behind: 0 }]]);

function outline(rows: readonly PanelRow[]): readonly string[] {
  return rows.map(describeRow);
}

function describeRow(row: PanelRow): string {
  switch (row.kind) {
    case 'section':
      return `${row.key} ${row.found}/${row.total}`;
    case 'remote':
      return `  ${row.name}: ${row.isEmpty === true ? 'nothing' : row.url}`;
    case 'folder':
      return `${'  '.repeat(row.depth)}${row.name}/`;
    case 'reference':
      return `${'  '.repeat(row.depth)}${row.label}`;
  }
}

describe('references panel', () => {
  it('groups references by kind and folder', () => {
    const rows = panelRows(references, remotes, distances, { filter: '', toggled: new Set() });
    expect(outline(rows)).toEqual([
      'branches 2/2',
      '  main',
      '  feature/',
      '    graph',
      'remotes 1/1',
      '  empty: nothing',
      '  origin: ../a.git',
      '    main',
      'stashes 1/1',
      '  On main: later',
      'tags 1/1',
    ]);
    const current = rows.find((row) => row.kind === 'reference' && row.item.isCurrent === true);
    expect(current).toMatchObject({ item: { name: 'feature/graph', distance: { ahead: 2 } } });
  });

  it('opens and closes sections and folders', () => {
    const toggled = new Set(['tags', 'branches:feature/', 'remotes']);
    const rows = panelRows(references, remotes, distances, { filter: '', toggled });
    expect(outline(rows)).toEqual([
      'branches 2/2',
      '  main',
      '  feature/',
      'remotes 1/1',
      'stashes 1/1',
      '  On main: later',
      'tags 1/1',
      '  v1.0',
    ]);
  });

  it('opens everything that contains a match while searching', () => {
    const toggled = new Set(['branches:feature/']);
    const rows = panelRows(references, remotes, distances, { filter: 'graph', toggled });
    expect(outline(rows)).toEqual(['branches 1/2', '  feature/', '    graph']);
  });

  it('keeps the branches of a remote that is gone, and the place to add the first one', () => {
    const options = { filter: '', toggled: new Set(['branches', 'stashes']) };
    const nothing = { remotes: [], leftOut: [] };
    const rows = panelRows(references, nothing, distances, options);
    expect(outline(rows)).toContain('  origin: null');
    const none = panelRows({ ...references, remoteBranches: [] }, nothing, distances, options);
    expect(outline(none)).toEqual(['branches 2/2', 'remotes 0/0', 'stashes 1/1', 'tags 1/1']);
  });

  it('does not join a remote with the only folder it contains', () => {
    const only = [{ remote: 'team/fork', name: 'feature/x', commit }];
    const options = { filter: 'feature/x', toggled: new Set<string>() };
    const rows = panelRows({ ...references, remoteBranches: only }, remotes, distances, options);
    expect(outline(rows)).toEqual(['remotes 1/1', '  team/fork: null', '    feature/', '      x']);
  });
});
