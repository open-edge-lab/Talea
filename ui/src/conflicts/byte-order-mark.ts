import type { ConflictPart } from '../generated/api';
import { versionsOf } from './lines';

/** Carattere invisibile con cui cominciano certi file, per dire in che codifica sono. */
const MARK = '\ufeff';

/** Un file senza il segno con cui comincia. */
export interface Unmarked {
  readonly parts: readonly ConflictPart[];
  /** Da rimettere davanti al risultato, qualunque cosa se ne sia scelta. Vuoto se non c'era. */
  readonly mark: string;
}

/**
 * Toglie il segno iniziale, se lo hanno tutte e due le versioni: fa parte del file, non della sua prima riga. Se lo ha
 * una sola è una differenza come le altre, e resta dov'è.
 */
export function withoutMark(parts: readonly ConflictPart[]): Unmarked {
  const [first, ...others] = parts;
  if (first === undefined) {
    return { parts, mark: '' };
  }
  const { ours, theirs } = versionsOf(first);
  const isMarked = [ours, theirs].every(([line]) => line?.startsWith(MARK) === true);
  return isMarked === true
    ? { parts: [withFirstLines(first), ...others], mark: MARK }
    : { parts, mark: '' };
}

function withFirstLines(part: ConflictPart): ConflictPart {
  switch (part.kind) {
    case 'same':
      return { ...part, lines: unmarked(part.lines) };
    case 'joined':
      return { ...part, lines: unmarked(part.lines), other: unmarked(part.other) };
    case 'clash':
      return {
        ...part,
        ours: unmarked(part.ours),
        theirs: unmarked(part.theirs),
        base: part.base === null ? null : unmarked(part.base),
      };
  }
}

function unmarked(lines: readonly string[]): string[] {
  return lines.map((line, index) => (index === 0 && line.startsWith(MARK) ? line.slice(1) : line));
}
