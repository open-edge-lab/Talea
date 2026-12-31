import { createWordComparison, type Range } from '../diff/words';
import type { ConflictPart, ConflictSide } from '../generated/api';
import { type HiddenTrait, hiddenTraits } from './endings';
import { versionsOf, withoutEnding } from './lines';

/** Righe uguali che si vedono prima e dopo ogni differenza. */
const CONTEXT = 3;
/** Nasconderne meno di così non farebbe risparmiare spazio. */
const FEWEST_FOLDED = 4;

/** Righe nascoste in un pezzo, contando da zero: da `from` compresa a `to` esclusa. */
export interface Fold {
  readonly from: number;
  readonly to: number;
}

/** Le righe uguali lontane da ciò che è cambiato. `null` se il pezzo si vede tutto. */
export function foldOf(parts: readonly ConflictPart[], index: number): Fold | null {
  const part = parts[index];
  if (part?.kind !== 'same') {
    return null;
  }
  const from = index === 0 ? 0 : CONTEXT;
  const to = part.lines.length - (index === parts.length - 1 ? 0 : CONTEXT);
  return to - from < FEWEST_FOLDED ? null : { from, to };
}

/** Un pezzo di file, come lo mostrano le due versioni affiancate. */
export interface Section {
  readonly part: ConflictPart;
  /** Quante righe vengono prima, in ogni versione. */
  readonly starts: Readonly<Record<ConflictSide, number>>;
  /** Parole diverse in ogni riga di uno scontro, se le righe si somigliano. */
  readonly words: Readonly<Record<ConflictSide, readonly (readonly Range[])[]>>;
  /** Perché si scontrano due versioni che sembrano uguali. */
  readonly traits: Readonly<Record<ConflictSide, readonly HiddenTrait[]>>;
}

const NOTHING = { ours: [], theirs: [] };

export function sectionsOf(parts: readonly ConflictPart[]): readonly Section[] {
  const compare = createWordComparison();
  let starts = { ours: 0, theirs: 0 };
  return parts.map((part) => {
    const { ours, theirs } = versionsOf(part);
    const isClash = part.kind === 'clash';
    const section = {
      part,
      starts,
      words: isClash === true ? wordsOf(part, compare) : NOTHING,
      traits:
        isClash === true
          ? { ours: hiddenTraits(ours, theirs), theirs: hiddenTraits(theirs, ours) }
          : NOTHING,
    };
    starts = { ours: starts.ours + ours.length, theirs: starts.theirs + theirs.length };
    return section;
  });
}

function wordsOf(
  { ours, theirs }: Extract<ConflictPart, { kind: 'clash' }>,
  compare: ReturnType<typeof createWordComparison>,
): Section['words'] {
  const compared = ours.map((line, index) => {
    const other = theirs[index];
    return other === undefined ? null : compare(withoutEnding(line), withoutEnding(other));
  });
  return {
    ours: compared.map((words) => words?.[0] ?? []),
    theirs: theirs.map((_, index) => compared[index]?.[1] ?? []),
  };
}
