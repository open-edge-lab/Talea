import type { ChosenLines } from '../generated/api';
import type { Block } from './blocks';

/** Riga cambiata: il segno dice in quale versione si trova, il numero a che punto. */
export type LineKey = `-${number}` | `+${number}`;

export function removedKey(line: number): LineKey {
  return `-${line}`;
}

export function addedKey(line: number): LineKey {
  return `+${line}`;
}

/** Righe di una modifica, nell'ordine in cui si leggono. */
export function keysOf(block: Block): readonly LineKey[] {
  if (block.kind === 'same') {
    return [];
  }
  return [
    ...block.removed.map((_, index) => removedKey(block.before + index)),
    ...block.added.map((_, index) => addedKey(block.after + index)),
  ];
}

/** Righe da una all'altra, comprese, in qualunque verso. */
export function between(all: readonly LineKey[], one: LineKey, other: LineKey): readonly LineKey[] {
  const [first, last] = [all.indexOf(one), all.indexOf(other)].sort((a, b) => a - b);
  return first === undefined || last === undefined || first < 0 ? [] : all.slice(first, last + 1);
}

/** Come le vuole il motore: numeri divisi per versione. */
export function toChosenLines(keys: Iterable<LineKey>): ChosenLines {
  const lines: { removed: number[]; added: number[] } = { removed: [], added: [] };
  for (const key of keys) {
    const number = Number(key.slice(1));
    lines[key.startsWith('-') === true ? 'removed' : 'added'].push(number);
  }
  return lines;
}
