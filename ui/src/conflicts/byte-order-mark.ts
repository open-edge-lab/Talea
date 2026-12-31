import type { ConflictPart } from '../generated/api';
import { type ResultLine, versionsOf } from './lines';

/** Carattere invisibile con cui cominciano certi file, per dire in che codifica sono. */
export const MARK = '\ufeff';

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

/**
 * Righe del risultato in cima al file, con il segno davanti a tutte se una versione sola lo aveva: scegliendo e
 * scrivendo la sua riga può non essere più la prima, e lì in mezzo i programmi non lo capirebbero.
 */
export function withMarkFirst(lines: readonly ResultLine[]): readonly ResultLine[] {
  // Più avanti nella sua versione fa parte del testo.
  const isMark = ({ text, source }: ResultLine) =>
    text.startsWith(MARK) && (source === null || source.line === 0);
  if (lines.slice(1).some(isMark) === false) {
    return lines;
  }
  return lines
    .map((line) => (isMark(line) === true ? { ...line, text: line.text.slice(1) } : line))
    .map((line, index) => (index === 0 ? { ...line, text: MARK + line.text } : line));
}

function unmarked(lines: readonly string[]): string[] {
  return lines.map((line, index) => (index === 0 && line.startsWith(MARK) ? line.slice(1) : line));
}
