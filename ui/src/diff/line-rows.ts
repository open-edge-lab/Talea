import type { ChangedBlock, Section } from './blocks';
import { createWordComparison, type Range } from './words';

/** Riga di un file, con la posizione che ha in quel file a partire da 1. */
export interface Side {
  readonly number: number;
  readonly text: string;
  /** Tratti diversi dalla riga corrispondente. Vuoto se è cambiata tutta o per niente. */
  readonly changes: readonly Range[];
}

/** Riga della pagina. */
export type LineRow =
  | {
      readonly kind: 'same';
      readonly before: number;
      readonly after: number;
      readonly text: string;
    }
  /** Una riga tolta, una aggiunta o le due affiancate. */
  | {
      readonly kind: 'changed';
      readonly block: ChangedBlock;
      readonly removed: Side | null;
      readonly added: Side | null;
    }
  | { readonly kind: 'fold'; readonly key: number; readonly lines: number };

/** Righe della pagina: con `isPaired` quelle tolte stanno accanto a quelle che le sostituiscono. */
export function rowsOf(sections: readonly Section[], isPaired: boolean): readonly LineRow[] {
  const compare = createWordComparison();
  return sections.flatMap((section): readonly LineRow[] => {
    if (section.kind === 'fold') {
      return [section];
    }
    const { block } = section;
    if (block.kind === 'same') {
      const { before, after, lines } = block;
      return lines.map((text, index) => ({
        kind: 'same',
        before: before + index,
        after: after + index,
        text,
      }));
    }
    const { removed, added } = sidesOf(block, compare);
    if (isPaired === true) {
      return Array.from({ length: Math.max(removed.length, added.length) }, (_, index) => ({
        kind: 'changed',
        block,
        removed: removed[index] ?? null,
        added: added[index] ?? null,
      }));
    }
    return [
      ...removed.map((side) => ({ kind: 'changed', block, removed: side, added: null }) as const),
      ...added.map((side) => ({ kind: 'changed', block, removed: null, added: side }) as const),
    ];
  });
}

/** Confronta parola per parola ogni riga tolta con quella che ha preso il suo posto. */
function sidesOf(block: ChangedBlock, compare: ReturnType<typeof createWordComparison>) {
  const words = block.removed.map((text, index) => {
    const other = block.added[index];
    return other === undefined ? null : compare(text, other);
  });
  const side = (position: 0 | 1, first: number) => (text: string, index: number) => ({
    number: first + index,
    text,
    changes: words[index]?.[position] ?? [],
  });
  return {
    removed: block.removed.map(side(0, block.before)),
    added: block.added.map(side(1, block.after)),
  };
}
