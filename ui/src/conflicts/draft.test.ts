import { describe, expect, it } from 'vitest';
import type { ConflictPart } from '../generated/api';
import {
  type Clash,
  compose,
  type Draft,
  EMPTY_DRAFT,
  editableText,
  isNoneTaken,
  isWholeTaken,
  linesIn,
  resultOf,
  takeEverywhere,
  toggleLine,
  toggleNone,
  toggleSide,
  undecidedIn,
  write,
} from './draft';

const clash: Clash = { kind: 'clash', ours: ['o1\n', 'o2\n'], theirs: ['t1\n'], base: ['b\n'] };
const parts: readonly ConflictPart[] = [
  { kind: 'same', lines: ['a\n'] },
  clash,
  { kind: 'joined', from: 'theirs', lines: ['new\n'], other: ['old\n'] },
  { kind: 'clash', ours: [], theirs: ['t2\n'], base: ['b2\n'] },
];

const composed = (draft: Draft) => compose(parts, draft, 'lf');

describe('draft of a conflict', () => {
  it('starts with what is already settled', () => {
    expect(composed(EMPTY_DRAFT)).toBe('a\nnew\n');
    expect(undecidedIn(parts, EMPTY_DRAFT)).toEqual([1, 3]);
  });

  it('takes both sides in the order they were chosen', () => {
    const theirs = toggleSide(EMPTY_DRAFT, 1, clash, 'theirs');
    const both = toggleSide(theirs, 1, clash, 'ours');
    expect(composed(both)).toBe('a\nt1\no1\no2\nnew\n');
    expect(isWholeTaken(clash, both.get(1), 'ours')).toBe(true);
    // Premuta di nuovo, una parte si lascia, e resta l'altra.
    expect(composed(toggleSide(both, 1, clash, 'theirs'))).toBe('a\no1\no2\nnew\n');
    const none = toggleSide(theirs, 1, clash, 'theirs');
    expect(undecidedIn(parts, none)).toEqual([1, 3]);
  });

  it('takes single lines, always in the order of the file', () => {
    const second = toggleLine(EMPTY_DRAFT, 1, { side: 'ours', line: 1 });
    const both = toggleLine(second, 1, { side: 'ours', line: 0 });
    expect(composed(both)).toBe('a\no1\no2\nnew\n');
    expect(isWholeTaken(clash, second.get(1), 'ours')).toBe(false);
    expect(composed(toggleLine(both, 1, { side: 'ours', line: 1 }))).toBe('a\no1\nnew\n');
  });

  it('can agree with who removed the lines', () => {
    const removed = parts[3] as Clash;
    const draft = toggleSide(EMPTY_DRAFT, 3, removed, 'ours');
    expect(isWholeTaken(removed, draft.get(3), 'ours')).toBe(true);
    expect(undecidedIn(parts, draft)).toEqual([1]);
    expect(composed(draft)).toBe('a\nnew\n');
    expect(composed(toggleSide(draft, 3, removed, 'theirs'))).toBe('a\nnew\nt2\n');
    expect(undecidedIn(parts, toggleSide(draft, 3, removed, 'ours'))).toEqual([1, 3]);
  });

  it('can keep neither side', () => {
    const none = toggleNone(toggleSide(EMPTY_DRAFT, 1, clash, 'ours'), 1);
    expect(isNoneTaken(none.get(1))).toBe(true);
    expect(isWholeTaken(clash, none.get(1), 'ours')).toBe(false);
    expect(composed(none)).toBe('a\nnew\n');
    expect(undecidedIn(parts, none)).toEqual([3]);
    expect(undecidedIn(parts, toggleNone(none, 1))).toEqual([1, 3]);
    expect(composed(toggleLine(none, 1, { side: 'theirs', line: 0 }))).toBe('a\nt1\nnew\n');
  });

  it('takes a side everywhere, and leaves what was written elsewhere', () => {
    const written = write(EMPTY_DRAFT, 0, ['A']);
    expect(composed(takeEverywhere(parts, written, 'theirs'))).toBe('A\nt1\nnew\nt2\n');
    expect(composed(takeEverywhere(parts, EMPTY_DRAFT, 'ours'))).toBe('a\no1\no2\nnew\n');
    expect(undecidedIn(parts, takeEverywhere(parts, EMPTY_DRAFT, 'ours'))).toEqual([]);
  });

  it('keeps what the user writes, empty lines included', () => {
    expect(composed(write(EMPTY_DRAFT, 1, ['x', '', 'y']))).toBe('a\nx\n\ny\nnew\n');
    expect(composed(write(EMPTY_DRAFT, 1, []))).toBe('a\nnew\n');
    expect(undecidedIn(parts, write(EMPTY_DRAFT, 1, []))).toEqual([3]);
    expect(composed(write(EMPTY_DRAFT, 1, ['']))).toBe('a\n\nnew\n');
  });

  it('reads the lines of a text, and tells an empty line from none', () => {
    expect(linesIn('', 3)).toEqual([]);
    expect(linesIn('\n', 0)).toEqual(['']);
    expect(linesIn('\n', 1)).toEqual(['', '']);
    expect(linesIn('a\n', 1)).toEqual(['a', '']);
  });
});

describe('line endings', () => {
  const windows: Clash = { kind: 'clash', ours: ['o\r\n', 'unix\n'], theirs: ['t'], base: null };

  it('stay as they were, and new lines get the usual one', () => {
    const draft = write(EMPTY_DRAFT, 0, ['o', 'new', 'unix']);
    expect(compose([windows], draft, 'crlf')).toBe('o\r\nnew\r\nunix\n');
  });

  it('are added where a last line is no longer the last', () => {
    const draft = toggleSide(toggleSide(EMPTY_DRAFT, 0, windows, 'theirs'), 0, windows, 'ours');
    expect(compose([windows], draft, 'crlf')).toBe('t\r\no\r\nunix\n');
  });

  it('are not added to a file that did not end with one', () => {
    const open: Clash = { kind: 'clash', ours: ['a\n', 'b'], theirs: ['c'], base: null };
    expect(compose([open], write(EMPTY_DRAFT, 0, ['a', 'mine']), 'lf')).toBe('a\nmine');
    expect(compose([open], write(EMPTY_DRAFT, 0, ['a', 'b']), 'lf')).toBe('a\nb');
  });

  it('are not shown while editing', () => {
    const lines = resultOf(windows, toggleSide(EMPTY_DRAFT, 0, windows, 'ours').get(0), 'crlf');
    expect(editableText(lines)).toBe('o\nunix');
  });
});
