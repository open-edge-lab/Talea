import { describe, expect, it } from 'vitest';
import type { DifferencePart } from '../generated/api';
import { blocksOf, foldSame, type Section } from './blocks';

const numbered = (from: number, count: number) =>
  Array.from({ length: count }, (_, index) => `line ${from + index}`);

function outline(sections: readonly Section[]): readonly string[] {
  return sections.map((section) => {
    if (section.kind === 'fold') {
      return `fold ${section.lines}`;
    }
    const { block } = section;
    return block.kind === 'same'
      ? `same ${block.before}/${block.after} x${block.lines.length}`
      : `changed ${block.before}/${block.after} -${block.removed.length} +${block.added.length}`;
  });
}

const parts: readonly DifferencePart[] = [
  { kind: 'same', lines: numbered(1, 20) },
  { kind: 'removed', lines: ['old'] },
  { kind: 'added', lines: ['new', 'newer'] },
  { kind: 'same', lines: numbered(22, 9) },
  { kind: 'added', lines: ['more'] },
  { kind: 'same', lines: numbered(31, 50) },
];

describe('difference blocks', () => {
  it('numbers both sides and hides what is far from the changes', () => {
    expect(outline(foldSame(blocksOf(parts), new Set()))).toEqual([
      'fold 17',
      'same 18/18 x3',
      'changed 21/21 -1 +2',
      'same 22/23 x9',
      'changed 31/32 -0 +1',
      'same 31/33 x3',
      'fold 47',
    ]);
  });

  it('shows again the lines of an expanded block', () => {
    const [first] = outline(foldSame(blocksOf(parts), new Set([1])));
    expect(first).toBe('same 1/1 x20');
  });

  it('keeps every line of the two files', () => {
    const blocks = blocksOf(parts);
    const old = blocks.flatMap((block) => (block.kind === 'same' ? block.lines : block.removed));
    const expected = parts.flatMap(({ kind, lines }) => (kind === 'added' ? [] : lines));
    expect(old).toEqual(expected);
  });
});
