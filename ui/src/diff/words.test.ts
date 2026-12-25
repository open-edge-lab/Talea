import { describe, expect, it } from 'vitest';
import { changedWords } from './words';

function marked(before: string, after: string): readonly [string, string] | null {
  const ranges = changedWords(before, after);
  if (ranges === null) {
    return null;
  }
  const mark = (text: string, side: 0 | 1) =>
    ranges[side].reduceRight(
      (result, { from, to }) =>
        `${result.slice(0, from)}[${result.slice(from, to)}]${result.slice(to)}`,
      text,
    );
  return [mark(before, 0), mark(after, 1)];
}

describe('changed words', () => {
  it('marks only what is different', () => {
    expect(marked('const città = oldValue + 1;', 'const città = newValue + 1;')).toEqual([
      'const città = [oldValue] + 1;',
      'const città = [newValue] + 1;',
    ]);
    expect(marked('call(first)', 'call(first, second)')).toEqual([
      'call(first)',
      'call(first[, second])',
    ]);
  });

  it('leaves unrelated lines alone', () => {
    expect(marked('import a from "b";', 'export default class Tree {}')).toBeNull();
    expect(marked('', 'something')).toBeNull();
  });

  it('gives up on enormous lines', () => {
    const line = 'word '.repeat(5000);
    expect(changedWords(line, `${line}more`)).toBeNull();
  });
});
