import type { ConflictPart, ConflictSide } from '../generated/api';

/** Riga di una delle due versioni, contando da zero nel suo pezzo di file. */
export interface TakenLine {
  readonly side: ConflictSide;
  readonly line: number;
}

/** Riga del risultato. */
export interface ResultLine {
  /** Con il suo fine riga, che all'ultima del file può mancare. */
  readonly text: string;
  /** Di chi è, se le due versioni non sono d'accordo. */
  readonly from: ConflictSide | 'you' | null;
  /** Dove si trova la stessa riga, per darle gli stessi colori. */
  readonly source: TakenLine | null;
}

/** Righe di un pezzo, come le vede ognuna delle due parti. */
export function versionsOf(part: ConflictPart): Readonly<Record<ConflictSide, readonly string[]>> {
  switch (part.kind) {
    case 'same':
      return { ours: part.lines, theirs: part.lines };
    case 'joined':
      return part.from === 'ours'
        ? { ours: part.lines, theirs: part.other }
        : { ours: part.other, theirs: part.lines };
    case 'clash':
      return { ours: part.ours, theirs: part.theirs };
  }
}

export function withoutEnding(line: string): string {
  return line.replace(/\r?\n$/, '');
}

/** Come va a capo una riga. Vuoto se è l'ultima del file, e non lo fa. */
export function endingOf(line: string): string {
  return line.slice(withoutEnding(line).length);
}

/** Testo di un pezzo del risultato, come si modifica. */
export function editableText(lines: readonly ResultLine[]): string {
  return lines.map(({ text }) => withoutEnding(text)).join('\n');
}
