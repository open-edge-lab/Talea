import { describe, expect, it } from 'vitest';
import type { References } from '../generated/api';
import { type PanelRow, panelRows } from './rows';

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
  workTrees: [{ path: '/work/talea', branch: 'feature/graph', commit, isCurrent: true }],
};
const distances = new Map([['feature/graph', { branch: 'feature/graph', ahead: 2, behind: 0 }]]);

function outline(rows: readonly PanelRow[]): readonly string[] {
  return rows.map(describeRow);
}

function describeRow(row: PanelRow): string {
  switch (row.kind) {
    case 'section':
      return `${row.key} ${row.found}/${row.total}`;
    case 'folder':
      return `${'  '.repeat(row.depth)}${row.name}/`;
    case 'reference':
      return `${'  '.repeat(row.depth)}${row.label}`;
  }
}

describe('references panel', () => {
  it('groups references by kind and folder', () => {
    const rows = panelRows(references, distances, { filter: '', toggled: new Set() });
    expect(outline(rows)).toEqual([
      'branches 2/2',
      '  main',
      '  feature/',
      '    graph',
      'remotes 1/1',
      '  origin/',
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
    const rows = panelRows(references, distances, { filter: '', toggled });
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
    const rows = panelRows(references, distances, { filter: 'graph', toggled });
    expect(outline(rows)).toEqual(['branches 1/2', '  feature/', '    graph']);
  });
});
