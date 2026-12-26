import type { Token } from './pieces';

/**
 * Colori delle righe di un testo.
 *
 * Un file ne può avere centinaia di migliaia: in questa forma passano da un thread all'altro senza
 * essere copiati, e diventano oggetti solo per le righe da disegnare.
 */
export interface LineColors {
  /** Classi CSS usate, a cui si riferiscono i tratti. */
  readonly names: readonly string[];
  /** Primo tratto di ogni riga, più il numero totale. */
  readonly starts: Uint32Array<ArrayBuffer>;
  /** Tre numeri per tratto: inizio e fine nella riga, posizione della classe in `names`. */
  readonly spans: Uint32Array<ArrayBuffer>;
}

/** Colori delle righe prima e dopo la modifica. */
export interface SideColors {
  readonly before: LineColors;
  readonly after: LineColors;
}

export const NO_COLORS: LineColors = {
  names: [],
  starts: new Uint32Array(),
  spans: new Uint32Array(),
};

/** Tratti colorati di una riga, contando da zero. */
export function tokensOf({ names, starts, spans }: LineColors, line: number): readonly Token[] {
  const [first = 0, end = 0] = [starts[line], starts[line + 1]];
  return Array.from({ length: end - first }, (_, index) => {
    const [from = 0, to = 0, name = 0] = spans.subarray((first + index) * 3);
    return { from, to, name: names[name] ?? '' };
  });
}
