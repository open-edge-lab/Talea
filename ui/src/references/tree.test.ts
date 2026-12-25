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
});
