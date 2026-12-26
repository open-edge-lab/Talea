import { describe, expect, it } from 'vitest';
import { blocksOf } from './blocks';
import { between, keysOf, toChosenLines } from './choice';

const blocks = blocksOf([
  { kind: 'same', lines: ['a'] },
  { kind: 'removed', lines: ['b', 'c'] },
  { kind: 'added', lines: ['B'] },
  { kind: 'same', lines: ['d'] },
  { kind: 'added', lines: ['e'] },
]);
const all = blocks.flatMap(keysOf);

describe('choice of lines', () => {
  it('names each line by version and number', () => {
    expect(all).toEqual(['-2', '-3', '+2', '+4']);
    expect(toChosenLines(all)).toEqual({ removed: [2, 3], added: [2, 4] });
  });

  it('extends in both directions', () => {
    expect(between(all, '-3', '+4')).toEqual(['-3', '+2', '+4']);
    expect(between(all, '+4', '-3')).toEqual(['-3', '+2', '+4']);
    expect(between(all, '+2', '+2')).toEqual(['+2']);
    expect(between(all, '+9', '+2')).toEqual([]);
  });
});
