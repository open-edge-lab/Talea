import { describe, expect, it } from 'vitest';
import type { ConflictPart } from '../generated/api';
import {
  type Clash,
  compose,
  type Draft,
  EMPTY_DRAFT,
  hasSameLines,
  isNoneTaken,
  isWholeTaken,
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
const typed = (draft: Draft, index: number, text: string) =>
  write(draft, index, parts[index] as ConflictPart, text, 'lf');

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
    const second = toggleLine(EMPTY_DRAFT, 1, clash, { side: 'ours', line: 1 });
    const both = toggleLine(second, 1, clash, { side: 'ours', line: 0 });
    expect(composed(both)).toBe('a\no1\no2\nnew\n');
    expect(isWholeTaken(clash, second.get(1), 'ours')).toBe(false);
    expect(composed(toggleLine(both, 1, clash, { side: 'ours', line: 1 }))).toBe('a\no1\nnew\n');
  });

  it('keeps the order of the sides while single lines come and go', () => {
    const one = toggleLine(EMPTY_DRAFT, 1, clash, { side: 'ours', line: 1 });
    const two = toggleSide(one, 1, clash, 'theirs');
    const all = toggleSide(two, 1, clash, 'ours');
    expect(composed(all)).toBe('a\no1\no2\nt1\nnew\n');
    expect(composed(toggleLine(all, 1, clash, { side: 'ours', line: 0 }))).toBe('a\no2\nt1\nnew\n');
    // Lasciando l'ultima lo scontro è di nuovo da decidere.
    const none = toggleSide(toggleSide(all, 1, clash, 'ours'), 1, clash, 'theirs');
    expect(undecidedIn(parts, none)).toEqual([1, 3]);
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
    expect(composed(toggleLine(none, 1, clash, { side: 'theirs', line: 0 }))).toBe('a\nt1\nnew\n');
  });

  it('takes a side everywhere, and leaves what was written elsewhere', () => {
    const written = typed(EMPTY_DRAFT, 0, 'A');
    expect(composed(takeEverywhere(parts, written, 'theirs'))).toBe('A\nt1\nnew\nt2\n');
    const ours = takeEverywhere(parts, EMPTY_DRAFT, 'ours');
    expect(composed(ours)).toBe('a\no1\no2\nnew\n');
    expect(undecidedIn(parts, ours)).toEqual([]);
    // Ripeterlo non cambia nulla: non sarebbe un passo da annullare.
    expect(takeEverywhere(parts, ours, 'ours')).toBe(ours);
    // Solo quella, anche dove si erano prese tutte e due.
    const both = toggleSide(ours, 1, clash, 'theirs');
    expect(composed(takeEverywhere(parts, both, 'ours'))).toBe('a\no1\no2\nnew\n');
  });

  it('keeps what the user writes, empty lines included', () => {
    expect(composed(typed(EMPTY_DRAFT, 1, 'x\n\ny'))).toBe('a\nx\n\ny\nnew\n');
    const none = typed(typed(EMPTY_DRAFT, 1, 'x'), 1, '');
    expect(composed(none)).toBe('a\nnew\n');
    expect(undecidedIn(parts, none)).toEqual([3]);
  });

  it('adds lines to what was written, and takes back only those', () => {
    const corrected = typed(toggleSide(EMPTY_DRAFT, 1, clash, 'ours'), 1, 'o1\no2 better');
    expect(isWholeTaken(clash, corrected.get(1), 'ours')).toBe(false);
    const more = toggleSide(corrected, 1, clash, 'theirs');
    expect(composed(more)).toBe('a\no1\no2 better\nt1\nnew\n');
    expect(composed(toggleSide(more, 1, clash, 'theirs'))).toBe('a\no1\no2 better\nnew\n');
    expect(composed(toggleSide(more, 1, clash, 'ours'))).toBe('a\no1\no2\no2 better\nt1\nnew\n');
  });

  it('tells when the lines taken are the same, whatever was written', () => {
    const ours = toggleSide(EMPTY_DRAFT, 1, clash, 'ours').get(1);
    const longer = typed(new Map([[1, ours ?? []]]), 1, 'o1\nmine\no2').get(1);
    expect(hasSameLines(ours, longer)).toBe(true);
    expect(hasSameLines(ours, typed(EMPTY_DRAFT, 1, 'o1').get(1))).toBe(false);
    expect(hasSameLines(ours, undefined)).toBe(false);
    expect(hasSameLines(undefined, undefined)).toBe(true);
  });
});
