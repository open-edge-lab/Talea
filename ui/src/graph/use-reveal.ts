import { type RefObject, useLayoutEffect, useRef } from 'react';
import { useWorkspaceState } from '../workspace/context';
import { ROW_HEIGHT } from './geometry';

/**
 * Porta in vista la riga scelta, solo quando l'utente ha appena scelto.
 *
 * Se è lontana la mette nella parte alta, così si vede anche ciò che viene dopo.
 */
export function useReveal(viewport: RefObject<HTMLElement | null>, index: number | null): void {
  const reveals = useWorkspaceState((state) => state.reveals);
  const handled = useRef(0);

  useLayoutEffect(() => {
    const element = viewport.current;
    if (element === null || index === null || handled.current === reveals) {
      return;
    }
    handled.current = reveals;
    // L'intestazione resta in cima e copre una riga.
    const height = element.clientHeight - ROW_HEIGHT;
    const top = index * ROW_HEIGHT;
    const isAbove = top < element.scrollTop;
    const isBelow = top + ROW_HEIGHT > element.scrollTop + height;
    if (isAbove === true || isBelow === true) {
      const isNear = Math.abs(top - element.scrollTop) < height * 1.5;
      const aligned = isAbove === true ? top : top + ROW_HEIGHT - height;
      element.scrollTop = isNear === true ? aligned : top - height / 3;
    }
  }, [viewport, index, reveals]);
}
