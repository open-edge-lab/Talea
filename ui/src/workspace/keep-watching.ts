import type { ErrorCode, RepositoryChange, RepositoryId } from '../generated/api';
import type { Failure, Transport } from '../transport/transport';

const FIRST_RETRY_MS = 1000;
const LONGEST_RETRY_MS = 30_000;

/** Rifiuti che si ripeterebbero uguali: riprovare non serve. */
const LASTING_REFUSALS: ReadonlySet<ErrorCode> = new Set([
  'repository_not_watchable',
  'repository_not_open',
  'session_required',
]);

export const EVERYTHING: RepositoryChange = { references: true, files: true };

/**
 * Tiene aggiornata la schermata di un repository mentre qualcuno la guarda.
 *
 * Con la pagina nascosta non si osserva nulla; quando torna visibile si rilegge tutto. Tornare alla
 * finestra fa sempre rileggere, perché non tutti i sistemi avvisano di ogni file salvato.
 *
 * Restituisce la funzione con cui smettere.
 */
export function keepWatching(
  transport: Transport,
  repository: RepositoryId,
  refresh: (change: RepositoryChange) => void,
): () => void {
  let watching = new AbortController();
  // All'apertura la prima lettura è già partita: ripeterla sarebbe lavoro sprecato.
  let isFirst = true;

  async function follow(signal: AbortSignal): Promise<void> {
    let delay = FIRST_RETRY_MS;
    const onStart = () => {
      delay = FIRST_RETRY_MS;
      if (isFirst === false) {
        refresh(EVERYTHING);
      }
      isFirst = false;
    };
    while (signal.aborted === false) {
      const failure = await transport.watch(repository, { onStart, onChange: refresh }, signal);
      if (failure === null || isLasting(failure) === true) {
        return;
      }
      await pause(delay, signal);
      delay = Math.min(delay * 2, LONGEST_RETRY_MS);
    }
  }

  const followVisibility = () => {
    watching.abort();
    if (document.visibilityState === 'visible') {
      watching = new AbortController();
      void follow(watching.signal);
    }
  };
  const refreshAll = () => refresh(EVERYTHING);

  followVisibility();
  document.addEventListener('visibilitychange', followVisibility);
  window.addEventListener('focus', refreshAll);
  return () => {
    watching.abort();
    document.removeEventListener('visibilitychange', followVisibility);
    window.removeEventListener('focus', refreshAll);
  };
}

function isLasting(failure: Failure): boolean {
  return failure.kind === 'engine' && LASTING_REFUSALS.has(failure.error.code);
}

/** Aspetta, ma non oltre il momento in cui si decide di smettere. */
function pause(duration: number, signal: AbortSignal): Promise<void> {
  return new Promise((done) => {
    const timer = setTimeout(done, duration);
    signal.addEventListener(
      'abort',
      () => {
        clearTimeout(timer);
        done();
      },
      { once: true },
    );
  });
}
