import type { DifferencePart } from '../generated/api';

/** Parte di un file. I numeri di riga partono da 1. */
export type Block =
  /** Righe uguali prima e dopo. */
  | {
      readonly kind: 'same';
      readonly before: number;
      readonly after: number;
      readonly lines: readonly string[];
    }
  /** Righe tolte e quelle che le sostituiscono. Uno dei due elenchi può essere vuoto. */
  | {
      readonly kind: 'changed';
      readonly before: number;
      readonly after: number;
      readonly removed: readonly string[];
      readonly added: readonly string[];
    };

export type ChangedBlock = Extract<Block, { kind: 'changed' }>;

/** Numera le righe e accoppia ogni gruppo di righe tolte con quelle aggiunte al loro posto. */
export function blocksOf(parts: readonly DifferencePart[]): readonly Block[] {
  const blocks: Block[] = [];
  let [before, after] = [1, 1];
  let open: ChangedBlock | null = null;
  const close = () => {
    if (open !== null) {
      blocks.push(open);
      open = null;
    }
  };
  for (const { kind, lines } of parts) {
    if (kind === 'same') {
      close();
      blocks.push({ kind, before, after, lines });
      before += lines.length;
      after += lines.length;
    } else {
      open ??= { kind: 'changed', before, after, removed: [], added: [] };
      open = { ...open, [kind]: [...open[kind], ...lines] };
      before += kind === 'removed' ? lines.length : 0;
      after += kind === 'added' ? lines.length : 0;
    }
  }
  close();
  return blocks;
}

/** Righe uguali mostrate prima e dopo ogni modifica. */
const CONTEXT = 3;
/** Nasconderne meno di così non farebbe risparmiare spazio. */
const FEWEST_FOLDED = 4;

/** Ciò che si vede nella pagina: righe, oppure un comando per mostrarne di nascoste. */
export type Section =
  | { readonly kind: 'block'; readonly block: Block }
  | { readonly kind: 'fold'; readonly key: number; readonly lines: number };

/**
 * Nasconde le righe uguali lontane dalle modifiche.
 *
 * `expanded` contiene le chiavi delle parti che l'utente ha già voluto vedere per intero.
 */
export function foldSame(
  blocks: readonly Block[],
  expanded: ReadonlySet<number>,
): readonly Section[] {
  return blocks.flatMap((block, index): readonly Section[] => {
    if (block.kind === 'changed' || expanded.has(block.before) === true) {
      return [{ kind: 'block', block }];
    }
    const head = index === 0 ? 0 : CONTEXT;
    const tail = index === blocks.length - 1 ? 0 : CONTEXT;
    const folded = block.lines.length - head - tail;
    if (folded < FEWEST_FOLDED) {
      return [{ kind: 'block', block }];
    }
    return [
      ...slice(block, 0, head),
      { kind: 'fold', key: block.before, lines: folded },
      ...slice(block, head + folded, block.lines.length),
    ];
  });
}

function slice(
  block: Extract<Block, { kind: 'same' }>,
  start: number,
  end: number,
): readonly Section[] {
  if (start === end) {
    return [];
  }
  const { before, after, lines } = block;
  return [
    {
      kind: 'block',
      block: {
        kind: 'same',
        before: before + start,
        after: after + start,
        lines: lines.slice(start, end),
      },
    },
  ];
}
