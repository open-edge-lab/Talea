import { describe, expect, it } from 'vitest';
import type { ConflictPart } from '../generated/api';
import { withoutMark } from './byte-order-mark';

const MARK = '\ufeff';
const clash = (ours: string, theirs: string): ConflictPart => ({
  kind: 'clash',
  ours: [ours, 'x\n'],
  theirs: [theirs],
  base: [`${MARK}was\n`],
});

describe('byte order mark', () => {
  it('belongs to the file, not to its first line', () => {
    const last: ConflictPart = { kind: 'same', lines: ['last\n'] };
    const { parts, mark } = withoutMark([clash(`${MARK}a\n`, `${MARK}b\n`), last]);
    expect(mark).toBe(MARK);
    expect(parts).toEqual([
      { kind: 'clash', ours: ['a\n', 'x\n'], theirs: ['b\n'], base: ['was\n'] },
      last,
    ]);
    expect(withoutMark([{ kind: 'same', lines: [`${MARK}a\n`, `${MARK}b\n`] }])).toEqual({
      parts: [{ kind: 'same', lines: ['a\n', `${MARK}b\n`] }],
      mark: MARK,
    });
    const joined: ConflictPart = {
      kind: 'joined',
      from: 'theirs',
      lines: [`${MARK}new\n`],
      other: [`${MARK}old\n`],
    };
    expect(withoutMark([joined]).parts).toEqual([
      { ...joined, lines: ['new\n'], other: ['old\n'] },
    ]);
  });

  it('stays where it is when only one version has it', () => {
    for (const parts of [[clash(`${MARK}a\n`, 'a\n')], [clash('a\n', 'b\n')], []]) {
      expect(withoutMark(parts)).toEqual({ parts, mark: '' });
    }
  });
});
