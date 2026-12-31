import { type RefObject, useEffect, useState } from 'react';

/** Vero mentre l'elemento è nello schermo o poco oltre. */
export function useIsNear(
  element: RefObject<HTMLElement | null>,
  viewport: RefObject<HTMLElement | null>,
): boolean {
  const [isNear, setIsNear] = useState(false);
  useEffect(() => {
    if (element.current === null) {
      return;
    }
    const observer = new IntersectionObserver(
      ([entry]) => setIsNear(entry?.isIntersecting === true),
      { root: viewport.current, rootMargin: '1500px 0px' },
    );
    observer.observe(element.current);
    return () => observer.disconnect();
  }, [element, viewport]);
  return isNear;
}
