import { describe, expect, it } from 'vitest';
import type { ConflictPart } from '../generated/api';
import { foldOf, sectionsOf } from './sections';

const same = (count: number): ConflictPart => ({
  kind: 'same',
  lines: Array.from({ length: count }, (_, line) => `${line}\n`),
});
const clash: ConflictPart = {
  kind: 'clash',
  ours: ['let area = 24;\n', 'only here\n'],
  theirs: ['let area = 32;\n'],
  base: null,
};

describe('sections of a file in conflict', () => {
  it('hide the equal lines far from what has changed', () => {
    const parts = [same(10), clash, same(10), clash, same(9), clash, same(10)];
    expect(foldOf(parts, 0)).toEqual({ from: 0, to: 7 });
    expect(foldOf(parts, 1)).toBeNull();
    expect(foldOf(parts, 2)).toEqual({ from: 3, to: 7 });
    // Tre prima e tre dopo: ne resterebbero nascoste solo tre.
    expect(foldOf(parts, 4)).toBeNull();
    expect(foldOf(parts, 6)).toEqual({ from: 3, to: 10 });
  });

  it('are numbered in each version, and show the words that differ', () => {
    const [, first, , second] = sectionsOf([same(2), clash, same(1), clash]);
    expect(first?.starts).toEqual({ ours: 2, theirs: 2 });
    expect(second?.starts).toEqual({ ours: 5, theirs: 4 });
    expect(first?.words.ours).toEqual([[{ from: 11, to: 13 }], []]);
    expect(first?.words.theirs).toEqual([[{ from: 11, to: 13 }]]);
  });
});
