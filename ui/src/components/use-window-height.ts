import { useSyncExternalStore } from 'react';

/** Altezza della finestra, aggiornata quando cambia. */
export function useWindowHeight(): number {
  return useSyncExternalStore(whenResized, () => window.innerHeight);
}

function whenResized(notify: () => void): () => void {
  window.addEventListener('resize', notify);
  return () => window.removeEventListener('resize', notify);
}
