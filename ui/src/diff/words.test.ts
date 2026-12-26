import { describe, expect, it } from 'vitest';
import { createWordComparison } from './words';

function marked(before: string, after: string): readonly [string, string] | null {
  const ranges = createWordComparison()(before, after);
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
    expect(marked(line, `${line}more`)).toBeNull();
  });

  it('gives up on the last lines of an enormous file', () => {
    const compare = createWordComparison();
    const line = 'word '.repeat(90);
    const compared = Array.from({ length: 1000 }, () => compare(line, `${line}more`));
    expect(compared[0]).not.toBeNull();
    expect(compared.at(-1)).toBeNull();
  });
});
