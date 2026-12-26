import { describe, expect, it } from 'vitest';
import { buildTree, pathOf, type TreeNode } from './tree';

function outline(nodes: readonly TreeNode<number>[]): readonly unknown[] {
  return nodes.map((node) =>
    node.kind === 'leaf' ? node.name : { [node.path]: outline(node.children) },
  );
}

describe('reference tree', () => {
  it('groups names by folder, simple names first', () => {
    const names = ['feature/one', 'main', 'feature/ui/two', 'fix/one'];
    const items = names.map((name, value) => ({ path: name.split('/'), value }));
    expect(outline(buildTree(items, ''))).toEqual([
      'main',
      { 'feature/': ['one', { 'feature/ui/': ['two'] }] },
      { 'fix/': ['one'] },
    ]);
  });

  it('does not go deeper than a panel can show', () => {
    expect(pathOf('feature/ui/colors')).toEqual(['feature', 'ui', 'colors']);
    const deep = pathOf('b/'.repeat(12_000).concat('end'));
    expect(deep.length).toBe(20);
    expect(deep.join('/')).toBe('b/'.repeat(12_000).concat('end'));
  });

  it('keeps on one row the folders that contain only another folder', () => {
    const [folder] = buildTree([{ path: ['team', 'ui', 'colors', 'dark'], value: 1 }], '');
    expect(folder).toMatchObject({
      kind: 'folder',
      name: 'team/ui/colors',
      path: 'team/ui/colors/',
    });
  });
});
