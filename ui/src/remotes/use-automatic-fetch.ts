import { useEffect } from 'react';
import { useChanges } from '../workspace/context';

/** Ogni quanto si chiede al remoto se c'è qualcosa di nuovo. */
const PERIOD_MS = 5 * 60_000;
/** Si guarda spesso l'ora: un computer sospeso non fa avanzare i timer. */
const LOOK_MS = 15_000;

/**
 * Mentre qualcuno guarda Talea, chiede ogni tanto al remoto se c'è qualcosa di nuovo.
 *
 * Il motore lo fa solo dove l'utente ha già usato il remoto, e senza disturbare.
 */
export function useAutomaticFetch(isOn: boolean): void {
  const changes = useChanges();
  useEffect(() => {
    if (isOn === false) {
      return;
    }
    let last = Number.NEGATIVE_INFINITY;
    const look = () => {
      const now = Date.now();
      if (document.visibilityState === 'visible' && now - last >= PERIOD_MS) {
        last = now;
        void changes.fetchQuietly();
      }
    };
    look();
    const timer = setInterval(look, LOOK_MS);
    document.addEventListener('visibilitychange', look);
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', look);
    };
  }, [changes, isOn]);
}
