import { type RefObject, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ConflictPart } from '../generated/api';
import type { Caret } from './caret';
import { clashesOf } from './draft';
import { foldOf } from './sections';

/** Dove mettere il cursore nel risultato. */
export interface CaretPlace {
  readonly part: number;
  readonly caret: Caret;
}

/** Dove si trova chi lavora su un conflitto: lo scontro in corso, le righe aperte, il cursore. */
export interface Places {
  readonly versions: RefObject<HTMLDivElement | null>;
  readonly result: RefObject<HTMLDivElement | null>;
  readonly clashes: readonly number[];
  /** Pezzo dello scontro in corso. `null` se non ce ne sono. */
  readonly current: number | null;
  /** Pezzi di cui si vogliono vedere tutte le righe. */
  readonly expanded: ReadonlySet<number>;
  readonly caret: CaretPlace | null;
  /** Passa allo scontro dopo o a quello prima. Da tastiera ci porta anche il fuoco. */
  readonly go: (step: 1 | -1, isByKey: boolean) => void;
  /**
   * Porta in vista un pezzo su cui si è appena fatto qualcosa. Il riquadro in cui lo si è fatto resta fermo: spostandosi
   * sotto il puntatore il clic finirebbe altrove.
   */
  readonly show: (part: number, where?: 'versions' | 'result') => void;
  readonly expand: (part: number, caret?: Caret) => void;
  readonly putCaret: (part: number, caret: Caret) => void;
  /** Esce da un pezzo del risultato con una freccia. Falso se non c'è nulla oltre. */
  readonly leave: (part: number, step: 1 | -1, column: number) => boolean;
}

/** Da dove si comincia. */
export interface Start {
  /** Pezzo da guardare per primo. Senza, è il primo scontro. */
  readonly first: number | undefined;
  readonly panel: RefObject<HTMLElement | null>;
  /** Vero se queste versioni hanno preso il posto di altre, che si stavano guardando. */
  readonly isAnother: boolean;
}

export function usePlaces(
  parts: readonly ConflictPart[],
  { first, panel, isAnother }: Start,
): Places {
  const versions = useRef<HTMLDivElement>(null);
  const result = useRef<HTMLDivElement>(null);
  const clashes = useMemo(() => clashesOf(parts), [parts]);
  const start = first ?? clashes[0] ?? null;
  const [chosen, setChosen] = useState(start);
  const [expanded, setExpanded] = useState<ReadonlySet<number>>(new Set());
  const [caret, setCaret] = useState<CaretPlace | null>(null);
  // Se le versioni cambiano, quello scontro può non esserci più.
  const current = chosen !== null && clashes.includes(chosen) === true ? chosen : start;

  // biome-ignore lint/correctness/useExhaustiveDependencies: solo quando il file si apre
  useEffect(() => {
    if (current !== null) {
      reveal(versions.current, current);
      reveal(result.current, current);
    }
    const { activeElement } = document;
    const isElsewhere =
      activeElement !== document.body && panel.current?.contains(activeElement) === false;
    if (isElsewhere === true) {
      // Mentre il file arrivava l'utente si è messo a scrivere altrove.
      return;
    }
    if (current === null || isAnother === true) {
      // Chi stava scrivendo non deve scegliere qualcosa con uno spazio.
      panel.current?.focus();
    } else {
      // Chi usa solo la tastiera comincia subito a scegliere.
      focusOn(versions.current, current);
    }
  }, []);

  const putCaret = useCallback((part: number, place: Caret) => {
    setCaret({ part, caret: place });
  }, []);

  const expand = useCallback(
    (part: number, place?: Caret) => {
      setExpanded((previous) => new Set(previous).add(part));
      if (place !== undefined) {
        putCaret(part, place);
      }
    },
    [putCaret],
  );

  const show = useCallback(
    (part: number, where?: 'versions' | 'result') => {
      if (parts[part]?.kind === 'clash') {
        setChosen(part);
      }
      const panes = { versions: versions.current, result: result.current };
      for (const name of ['versions', 'result'] as const) {
        if (name !== where && isInView(panes[name], part) === false) {
          reveal(panes[name], part);
        }
      }
    },
    [parts],
  );

  const leave = useCallback(
    (part: number, step: 1 | -1, column: number) => {
      const next = parts[part + step];
      if (next === undefined) {
        return false;
      }
      const line = step === 1 ? 0 : Number.POSITIVE_INFINITY;
      if (foldOf(parts, part + step) === null) {
        putCaret(part + step, { line, column });
      } else {
        expand(part + step, { line, column });
      }
      return true;
    },
    [parts, expand, putCaret],
  );

  const go = (step: 1 | -1, isByKey: boolean) => {
    const at = current === null ? 0 : clashes.indexOf(current);
    const next = clashes[(at + step + clashes.length) % clashes.length];
    if (next === undefined) {
      return;
    }
    setChosen(next);
    reveal(versions.current, next);
    reveal(result.current, next);
    if (isByKey === false) {
      return;
    }
    if (result.current?.contains(document.activeElement) === true) {
      putCaret(next, { line: 0, column: 0 });
    } else {
      focusOn(versions.current, next);
    }
  };

  return { versions, result, clashes, current, expanded, caret, go, show, expand, putCaret, leave };
}

function find(pane: HTMLElement | null, part: number): HTMLElement | null {
  return pane?.querySelector<HTMLElement>(`[data-part="${part}"]`) ?? null;
}

/** Posizione di un pezzo rispetto all'inizio di ciò che si vede. */
function offsetOf(pane: HTMLElement, element: HTMLElement): number {
  return element.getBoundingClientRect().top - pane.getBoundingClientRect().top;
}

/** Lascia vedere qualche riga di ciò che viene prima, o l'inizio del file se è lì vicino. */
function reveal(pane: HTMLElement | null, part: number): void {
  const element = find(pane, part);
  if (pane === null || element === null) {
    return;
  }
  const top = pane.scrollTop + offsetOf(pane, element);
  const isNearStart = top + element.clientHeight < pane.clientHeight;
  pane.scrollTop = isNearStart === true ? 0 : top - pane.clientHeight / 4;
}

function isInView(pane: HTMLElement | null, part: number): boolean {
  const element = find(pane, part);
  if (pane === null || element === null) {
    return true;
  }
  const top = offsetOf(pane, element);
  return top < pane.clientHeight - 40 && top + element.clientHeight > 40;
}

function focusOn(pane: HTMLElement | null, part: number): void {
  find(pane, part)
    ?.querySelector<HTMLElement>('.compose-take input')
    ?.focus({ preventScroll: true });
}
