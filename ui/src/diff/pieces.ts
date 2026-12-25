import type { Range } from './words';

/** Tratto di riga da colorare. `name` è la classe CSS. */
export interface Token extends Range {
  readonly name: string;
}

/** Pezzo di riga con lo stesso aspetto. */
export interface Piece {
  readonly text: string;
  readonly name: string | null;
  readonly isChanged: boolean;
}

/** Divide una riga dove cambia il colore oppure comincia o finisce un tratto modificato. */
export function piecesOf(
  text: string,
  tokens: readonly Token[],
  changes: readonly Range[],
): readonly Piece[] {
  const edges = new Set([0, text.length]);
  for (const { from, to } of [...tokens, ...changes]) {
    edges.add(from).add(to);
  }
  const positions = [...edges].filter((edge) => edge <= text.length).sort((a, b) => a - b);
  const pieces: Piece[] = [];
  let [token, change] = [0, 0];
  for (const [index, from] of positions.entries()) {
    const to = positions[index + 1];
    if (to === undefined) {
      break;
    }
    while ((tokens[token]?.to ?? Number.POSITIVE_INFINITY) <= from) {
      token += 1;
    }
    while ((changes[change]?.to ?? Number.POSITIVE_INFINITY) <= from) {
      change += 1;
    }
    const color = tokens[token];
    const isChanged = (changes[change]?.from ?? Number.POSITIVE_INFINITY) <= from;
    const name = color !== undefined && color.from <= from ? color.name : null;
    pieces.push({ text: text.slice(from, to), name, isChanged });
  }
  return pieces;
}
