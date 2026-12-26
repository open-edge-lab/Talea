import { describe, expect, it } from 'vitest';
import { isTaken, nameProblem, toReferenceName } from './names';

describe('names of branches and tags', () => {
  it('follow the rules of git', () => {
    for (const valid of ['main', 'feature/ramo-è-🌱', 'v1.0', 'a.b/c@d', 'x{y}', '@a']) {
      expect(nameProblem(valid), valid).toBeNull();
    }
    const invalid = ['-d', 'a b', 'a..b', '.a', 'a/.b', 'a.', 'a/', '/a', 'a//b', 'a.lock', 'a~1'];
    for (const name of [...invalid, 'a^', 'a:b', 'a?', 'a*', 'a[b', 'a\\b', 'a@{1}', '@', 'HEAD']) {
      expect(nameProblem(name), name).toBe('invalid');
    }
    expect(nameProblem('')).toBe('empty');
    expect(toReferenceName('  my new  branch ')).toBe('my-new-branch');
  });

  it('cannot be inside one another', () => {
    const known = ['main', 'feature/one'];
    expect(isTaken('main', known)).toBe(true);
    expect(isTaken('main/x', known)).toBe(true);
    expect(isTaken('feature', known)).toBe(true);
    expect(isTaken('feature/two', known)).toBe(false);
    expect(isTaken('mainly', known)).toBe(false);
  });
});
