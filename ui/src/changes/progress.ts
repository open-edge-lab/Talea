import type { StoreApi } from 'zustand/vanilla';
import type { ChangesState } from './changes-state';

/** Dopo quanto si dice che una modifica è in corso. */
const SLOW_MS = 700;

/** Esegue un lavoro e, se dura, lo annuncia. */
export type Progress = <T>(work: () => Promise<T>) => Promise<T>;

/**
 * Una modifica che dura si annuncia: altrimenti sembrerebbe che il clic non sia servito.
 *
 * L'avviso resta finché non si vede il risultato: un lavoro che comincia appena ne finisce un altro, come
 * rileggere il repository, ne è la continuazione.
 */
export function createProgress(changes: StoreApi<ChangesState>): Progress {
  let working = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const begin = () => {
    working += 1;
    if (working === 1) {
      // L'avviso precedente parla di qualcosa che non è più l'ultima cosa successa.
      timer = setTimeout(() => changes.setState({ isBusy: true, notice: null }), SLOW_MS);
    }
  };
  const end = () => {
    working -= 1;
    if (working === 0) {
      clearTimeout(timer);
      changes.setState({ isBusy: false });
    }
  };
  return async (work) => {
    begin();
    try {
      return await work();
    } finally {
      // Fra un istante, così chi continua fa in tempo a cominciare.
      setTimeout(end, 0);
    }
  };
}
