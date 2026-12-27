import { type RefObject, useLayoutEffect, useRef } from 'react';

/** Distanza dalla fine entro cui si considera di essere in fondo. */
const NEAR_END = 24;

/**
 * Tiene in vista la fine di un elenco che cresce, o che cambia altezza, finché chi guarda non risale.
 * Un elenco ridotto a niente non cambia nulla: riaprendolo si ritrova lo stesso punto.
 */
export function useFollowedEnd(list: RefObject<HTMLElement | null>, content: unknown): void {
  const isFollowing = useRef(true);
  const lastTop = useRef(0);

  useLayoutEffect(() => {
    const { current: scrolled } = list;
    if (scrolled === null) {
      return;
    }
    const notice = () => {
      const { scrollTop, scrollHeight, clientHeight } = scrolled;
      if (clientHeight > 0) {
        const isNearEnd = scrollHeight - scrollTop - clientHeight <= NEAR_END;
        // Anche un elenco che si accorcia si allontana dalla fine: smette di seguirla solo chi risale.
        const isGoingUp = scrollTop < lastTop.current;
        isFollowing.current = isNearEnd || (isFollowing.current && isGoingUp === false);
        lastTop.current = scrollTop;
      }
    };
    const observer = new ResizeObserver(() => {
      if (isFollowing.current === true) {
        scrolled.scrollTop = scrolled.scrollHeight;
      }
      notice();
    });
    observer.observe(scrolled);
    scrolled.addEventListener('scroll', notice, { passive: true });
    return () => {
      observer.disconnect();
      scrolled.removeEventListener('scroll', notice);
    };
  }, [list]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: si scorre proprio quando cambia il contenuto
  useLayoutEffect(() => {
    if (isFollowing.current === true && list.current !== null) {
      list.current.scrollTop = list.current.scrollHeight;
      lastTop.current = list.current.scrollTop;
    }
  }, [list, content]);
}
