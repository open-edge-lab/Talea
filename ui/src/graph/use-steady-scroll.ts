import { type RefObject, useLayoutEffect, useRef } from 'react';
import { useHistoryState } from '../workspace/context';
import { ROW_HEIGHT } from './geometry';

/**
 * Tiene ferme sullo schermo le righe che si stanno guardando quando sopra ne arrivano di nuove.
 *
 * In cima all'elenco invece le novità si vedono comparire. `offset` sono le righe che precedono la
 * storia.
 */
export function useSteadyScroll(viewport: RefObject<HTMLElement | null>, offset: number): void {
  const shift = useHistoryState((state) => state.shift);
  const previous = useRef({ shift, offset });

  useLayoutEffect(() => {
    const element = viewport.current;
    const inserted = shift === previous.current.shift ? 0 : shift.rows;
    const rows = inserted + offset - previous.current.offset;
    previous.current = { shift, offset };
    if (element !== null && element.scrollTop > 0 && rows !== 0) {
      element.scrollTop += rows * ROW_HEIGHT;
    }
  }, [viewport, shift, offset]);
}
