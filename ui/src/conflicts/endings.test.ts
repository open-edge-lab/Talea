import { describe, expect, it } from 'vitest';
import type { ConflictPart } from '../generated/api';
import { type Clash, compose, EMPTY_DRAFT, takeEverywhere, toggleSide } from './draft';
import { haveOneEnding, hiddenTraits, isMixed, withOneEnding } from './endings';

const clash = (ours: string[], theirs: string[]): Clash => ({
  kind: 'clash',
  ours,
  theirs,
  base: null,
});

describe('what two versions hide', () => {
  it('is told only where they differ', () => {
    const cases = [
      [['a\r\n'], ['a\n'], ['crlf'], ['lf']],
      [['a\r\n', 'b\n'], ['a\n'], ['mixed'], ['lf']],
      [['a\n'], ['a'], [], ['no_final_newline']],
      [['\ufeffa\r\n'], ['a'], ['byte_order_mark'], ['no_final_newline']],
      [['a\n'], ['b\n'], [], []],
      [['a\r\n', 'b'], [], [], []],
    ] as const;
    for (const [ours, theirs, aboutOurs, aboutTheirs] of cases) {
      expect(hiddenTraits(ours, theirs)).toEqual(aboutOurs);
      expect(hiddenTraits(theirs, ours)).toEqual(aboutTheirs);
    }
  });
});

describe('a result that ends its lines in two ways', () => {
  // Un branch ha convertito il file: ogni riga è cambiata.
  const parts: readonly ConflictPart[] = [
    clash(['a\r\n', 'b\r\n'], ['a\n', 'x\n']),
    { kind: 'joined', from: 'theirs', lines: ['c\n', 'd'], other: ['c\r\n', 'd'] },
  ];

  it('is noticed, and can be made to use one', () => {
    expect(haveOneEnding(parts)).toBe(true);
    expect(isMixed(parts, EMPTY_DRAFT)).toBe(false);
    const ours = takeEverywhere(parts, EMPTY_DRAFT, 'ours');
    expect(isMixed(parts, ours)).toBe(true);
    const windows = withOneEnding(parts, ours, 'crlf');
    expect(compose(parts, windows, 'lf')).toBe('a\r\nb\r\nc\r\nd');
    expect(windows.get(0)).toBe(ours.get(0));
    expect(compose(parts, withOneEnding(parts, ours, 'lf'), 'lf')).toBe('a\nb\nc\nd');
    // Ciò che non si è ancora deciso resta da decidere.
    expect(withOneEnding(parts, EMPTY_DRAFT, 'lf')).toBe(EMPTY_DRAFT);
  });

  it('is nothing new where a version already did it', () => {
    expect(haveOneEnding([clash(['a\r\n', 'b\n'], ['a\n'])])).toBe(false);
  });
});

describe('a mark that only one version has', () => {
  it('stays at the beginning of the file', () => {
    const part = clash(['ours\n'], ['\ufefftheirs\n', '\ufefflater\n']);
    const theirs = toggleSide(EMPTY_DRAFT, 0, part, 'theirs');
    expect(compose([part], theirs, 'lf')).toBe('\ufefftheirs\n\ufefflater\n');
    const both = toggleSide(toggleSide(EMPTY_DRAFT, 0, part, 'ours'), 0, part, 'theirs');
    expect(compose([part], both, 'lf')).toBe('\ufeffours\ntheirs\n\ufefflater\n');
  });
});
