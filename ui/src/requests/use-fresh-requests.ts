import { useEffect, useMemo, useRef } from 'react';
import { useAccounts } from '../accounts/accounts';
import { useChanges, useWorkspaceState } from '../workspace/context';

/** Tornando alla finestra si rileggono, ma non a ogni passaggio. */
const PAUSE_MS = 30_000;
const PERIOD_MS = 5 * 60_000;
/** Si guarda spesso l'ora: un computer sospeso non fa avanzare i timer. */
const LOOK_MS = 15_000;

/**
 * Rilegge le richieste di unione quando possono essere cambiate: se si collega un account, se arriva qualcosa da un
 * remoto, tornando alla finestra dal sito. E ogni tanto, se `isAutomatic`.
 */
export function useFreshRequests(isAutomatic: boolean): void {
  const changes = useChanges();
  const { version } = useAccounts();
  // Le righe del grafo e i file di lavoro vengono prima. I remoti si aspettano: quando si conoscono sembrerebbero
  // cambiati, e si chiederebbe tutto due volte.
  const isReady = useWorkspaceState((state) => state.refreshes > 0 && state.areRemotesKnown);
  const remotes = useWorkspaceState((state) => state.remotes);
  const references = useWorkspaceState((state) => state.references);
  const received = useMemo(
    () =>
      references.kind === 'ready'
        ? references.value.remoteBranches.map(({ commit }) => commit).join()
        : '',
    [references],
  );
  const last = useRef(0);

  // biome-ignore lint/correctness/useExhaustiveDependencies: sono i motivi per rileggere
  useEffect(() => {
    if (isReady === true) {
      last.current = Date.now();
      void changes.readRequests();
    }
  }, [changes, isReady, version, remotes, received]);

  useEffect(() => {
    const readAfter = (pause: number) => {
      const isTime = Date.now() - last.current >= pause;
      if (last.current > 0 && isTime === true && document.visibilityState === 'visible') {
        last.current = Date.now();
        void changes.readRequests();
      }
    };
    const onFocus = () => readAfter(PAUSE_MS);
    window.addEventListener('focus', onFocus);
    const timer =
      isAutomatic === true ? setInterval(() => readAfter(PERIOD_MS), LOOK_MS) : undefined;
    return () => {
      window.removeEventListener('focus', onFocus);
      clearInterval(timer);
    };
  }, [changes, isAutomatic]);
}
