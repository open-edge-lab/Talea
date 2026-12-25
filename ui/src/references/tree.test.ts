import { describe, expect, it } from 'vitest';
import { buildTree, type TreeNode } from './tree';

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

  it('keeps on one row the folders that contain only another folder', () => {
    const [folder] = buildTree([{ path: ['team', 'ui', 'colors', 'dark'], value: 1 }], '');
    expect(folder).toMatchObject({
      kind: 'folder',
      name: 'team/ui/colors',
      path: 'team/ui/colors/',
    });
  });
});
