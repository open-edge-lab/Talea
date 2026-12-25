/** Tratto di una riga, da `from` compreso a `to` escluso. */
export interface Range {
  readonly from: number;
  readonly to: number;
}

/** Oltre questo prodotto fra le parole delle due righe il confronto costa più di quanto aiuti. */
const MOST_COMPARISONS = 40_000;
/** Con meno parole in comune le due righe non sono la stessa riga modificata. */
const FEWEST_COMMON = 0.5;

const WORDS = /[\p{L}\p{N}_]+|\s+|[^\p{L}\p{N}_\s]/gu;
const isWord = (word: string) => /^[\p{L}\p{N}_]/u.test(word);

/**
 * Tratti cambiati fra due righe che si somigliano, rispettivamente nella prima e nella seconda.
 *
 * `null` se sono troppo diverse: in quel caso evidenziare singole parole confonderebbe.
 */
export function changedWords(
  before: string,
  after: string,
): readonly [readonly Range[], readonly Range[]] | null {
  const old = before.match(WORDS) ?? [];
  const current = after.match(WORDS) ?? [];
  if (old.length * current.length > MOST_COMPARISONS) {
    return null;
  }
  const [keptOld, keptCurrent] = commonWords(old, current);
  const longest = Math.max(old.filter(isWord).length, current.filter(isWord).length);
  const common = old.filter((word, index) => isWord(word) && keptOld.has(index)).length;
  if (common === 0 || common < longest * FEWEST_COMMON) {
    return null;
  }
  return [rangesOutside(old, keptOld), rangesOutside(current, keptCurrent)];
}

/** Posizioni delle parole comuni ai due elenchi, nello stesso ordine: la sequenza più lunga. */
function commonWords(
  old: readonly string[],
  current: readonly string[],
): readonly [ReadonlySet<number>, ReadonlySet<number>] {
  const width = current.length + 1;
  // Cella (i, j): lunghezza della sequenza comune a partire dalla parola i e dalla parola j.
  const lengths = new Uint16Array((old.length + 1) * width);
  const at = (i: number, j: number) => lengths[i * width + j] ?? 0;
  for (let i = old.length - 1; i >= 0; i -= 1) {
    for (let j = current.length - 1; j >= 0; j -= 1) {
      lengths[i * width + j] =
        old[i] === current[j] ? at(i + 1, j + 1) + 1 : Math.max(at(i + 1, j), at(i, j + 1));
    }
  }
  const [keptOld, keptCurrent] = [new Set<number>(), new Set<number>()];
  let [i, j] = [0, 0];
  while (i < old.length && j < current.length) {
    if (old[i] === current[j]) {
      keptOld.add(i);
      keptCurrent.add(j);
      i += 1;
      j += 1;
    } else if (at(i + 1, j) >= at(i, j + 1)) {
      i += 1;
    } else {
      j += 1;
    }
  }
  return [keptOld, keptCurrent];
}

/** Unisce le parole vicine non conservate in tratti continui. */
function rangesOutside(words: readonly string[], kept: ReadonlySet<number>): readonly Range[] {
  const ranges: Range[] = [];
  let position = 0;
  for (const [index, word] of words.entries()) {
    const to = position + word.length;
    if (kept.has(index) === false) {
      const last = ranges.at(-1);
      if (last !== undefined && last.to === position) {
        ranges[ranges.length - 1] = { from: last.from, to };
      } else {
        ranges.push({ from: position, to });
      }
    }
    position = to;
  }
  return ranges;
}
