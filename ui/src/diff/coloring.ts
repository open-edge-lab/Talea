import type { SideColors } from './colors';

/** I due file interi: l'analisi di un frammento sbaglierebbe, per esempio, dentro un commento. */
export interface ColoringRequest {
  readonly path: string;
  readonly before: readonly string[];
  readonly after: readonly string[];
}

/** Un file preparato apposta può occupare un analizzatore per ore: oltre si rinuncia ai colori. */
const LONGEST_MS = 5000;

/** Thread già avviato e senza niente da fare, con gli analizzatori che ha usato già pronti. */
let idle: Worker | null = null;

/**
 * Colora il codice in un altro thread, così la pagina risponde sempre.
 *
 * `null` se ci vuole troppo tempo o se `signal` dice che non serve più.
 */
export function colorsOf(
  request: ColoringRequest,
  signal: AbortSignal,
): Promise<SideColors | null> {
  const worker =
    idle ?? new Worker(new URL('./coloring.worker.ts', import.meta.url), { type: 'module' });
  idle = null;
  return new Promise((done) => {
    const finish = (colors: SideColors | null) => {
      clearTimeout(timer);
      signal.removeEventListener('abort', giveUp);
      if (colors === null || idle !== null) {
        worker.terminate();
      } else {
        idle = worker;
      }
      done(colors);
    };
    const giveUp = () => finish(null);
    const timer = setTimeout(giveUp, LONGEST_MS);
    signal.addEventListener('abort', giveUp, { once: true });
    worker.onmessage = ({ data }: MessageEvent<SideColors>) => finish(data);
    worker.onerror = giveUp;
    worker.postMessage(request);
  });
}
