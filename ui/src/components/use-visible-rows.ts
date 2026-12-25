import { type RefObject, useLayoutEffect, useState } from 'react';

/** Righe preparate oltre il bordo, perché lo scorrimento le trovi già pronte. */
const SPARE_ROWS = 12;
/** L'intervallo si sposta a scatti: ridisegnare a ogni riga che entra sarebbe lavoro sprecato. */
const STEP_ROWS = 6;

export interface RowRange {
  readonly first: number;
  /** Compresa. Vale -1 se non ci sono righe. */
  readonly last: number;
}

/**
 * Righe da disegnare di un elenco lungo, tutte della stessa altezza.
 *
 * `viewport` è l'elemento che scorre e `list` quello alto quanto tutte le righe, che può avere altro
 * contenuto sopra di sé.
 */
export function useVisibleRows(
  viewport: RefObject<HTMLElement | null>,
  list: RefObject<HTMLElement | null>,
  options: { readonly count: number; readonly rowHeight: number },
): RowRange {
  const { count, rowHeight } = options;
  const [range, setRange] = useState<RowRange>({ first: 0, last: SPARE_ROWS });

  useLayoutEffect(() => {
    const [scrolled, rows] = [viewport.current, list.current];
    if (scrolled === null || rows === null) {
      return;
    }
    const measure = () => {
      const top = scrolled.getBoundingClientRect().top - rows.getBoundingClientRect().top;
      const bottom = top + scrolled.clientHeight;
      const first = Math.floor((top / rowHeight - SPARE_ROWS) / STEP_ROWS) * STEP_ROWS;
      const last = Math.ceil((bottom / rowHeight + SPARE_ROWS) / STEP_ROWS) * STEP_ROWS;
      setRange((previous) =>
        previous.first === first && previous.last === last ? previous : { first, last },
      );
    };
    measure();
    scrolled.addEventListener('scroll', measure, { passive: true });
    const observer = new ResizeObserver(measure);
    observer.observe(scrolled);
    // Se cresce ciò che sta sopra, l'elenco si sposta senza che nessuno scorra: per accorgersene si
    // osserva tutto il contenuto, che sta nel primo elemento.
    if (scrolled.firstElementChild !== null) {
      observer.observe(scrolled.firstElementChild);
    }
    return () => {
      scrolled.removeEventListener('scroll', measure);
      observer.disconnect();
    };
  }, [viewport, list, rowHeight]);

  return { first: Math.max(0, range.first), last: Math.min(count - 1, range.last) };
}

/** Numeri delle righe di un intervallo. */
export function rowsIn({ first, last }: RowRange): readonly number[] {
  return Array.from({ length: Math.max(0, last - first + 1) }, (_, index) => first + index);
}
