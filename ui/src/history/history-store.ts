import { createStore, type StoreApi } from 'zustand/vanilla';
import type { HistoryRow, HistoryView, RepositoryId } from '../generated/api';
import { createLatest } from '../state/latest';
import type { Failure, Transport } from '../transport/transport';

/** Righe chieste insieme: abbastanza da riempire più di uno schermo. */
const PAGE_ROWS = 200;
/** Pausa prima di chiedere come procede una lettura ancora in corso. */
const PROGRESS_DELAY_MS = 150;

/** Parte della storia già ricevuta. */
export interface HistoryState {
  readonly view: HistoryView;
  readonly rowCount: number;
  readonly isComplete: boolean;
  /** Corsie che bastano alle righe ricevute finora: aumenta soltanto, finché non cambia la vista. */
  readonly laneCount: number;
  /** Riga del commit su cui si lavora. */
  readonly headRow: number | null;
  readonly pages: ReadonlyMap<number, readonly HistoryRow[]>;
  /** Cambia quando le righe ricevute prima non valgono più. */
  readonly revision: number | null;
  /** Righe di cui si è spostato, con l'ultima rilettura, ciò che era sullo schermo. */
  readonly shift: { readonly rows: number };
  readonly failure: Failure | null;
}

export interface HistoryStore {
  readonly state: StoreApi<HistoryState>;
  /** Fa arrivare le prime righe, prima ancora di sapere quante ne servono. */
  readonly start: () => Promise<void>;
  /** Fa arrivare le righe indicate, se mancano. */
  readonly need: (first: number, last: number) => void;
  readonly show: (view: HistoryView) => void;
  /** Rilegge la stessa vista: i riferimenti sono cambiati. */
  readonly reload: () => Promise<void>;
  readonly close: () => void;
}

const EMPTY: Omit<HistoryState, 'view'> = {
  rowCount: 0,
  isComplete: false,
  laneCount: 1,
  headRow: null,
  pages: new Map(),
  revision: null,
  shift: { rows: 0 },
  failure: null,
};

export function createHistoryStore(transport: Transport, repository: RepositoryId): HistoryStore {
  const state = createStore<HistoryState>(() => ({ ...EMPTY, view: {} }));
  const views = createLatest();
  let isWanted = views.start();
  let requested = new Set<number>();
  let visible = { first: 0, last: 0 };
  /** Spostamento già noto, da applicare insieme alle righe nuove. */
  let pendingShift = 0;
  let timer: ReturnType<typeof setTimeout> | null = null;

  async function requestPage(page: number): Promise<void> {
    requested.add(page);
    const isCurrent = isWanted;
    const { view } = state.getState();
    const from = page * PAGE_ROWS;
    const result = await transport.call('history.rows', {
      repository,
      view,
      from,
      count: PAGE_ROWS,
    });
    if (isCurrent() === false) {
      return;
    }
    requested.delete(page);
    if (result.ok === false) {
      state.setState({ failure: result.failure });
      return;
    }
    const { rows, laneCount, ...summary } = result.value;
    const isSameHistory = state.getState().revision === summary.revision;
    const pages = new Map(isSameHistory === true ? state.getState().pages : []);
    pages.set(page, rows);
    const needed = [laneCount, state.getState().laneCount, ...rows.map(lanesOf)];
    const shift = pendingShift === 0 ? state.getState().shift : { rows: pendingShift };
    pendingShift = 0;
    state.setState({ ...summary, laneCount: Math.max(...needed), pages, shift, failure: null });
    if (summary.isComplete === false) {
      followProgress();
    }
    // Se la storia è cambiata, anche le altre righe in vista vanno chieste di nuovo.
    needVisible();
  }

  /** Durante la prima lettura le righe aumentano da sole: ogni tanto si guarda a che punto è. */
  function followProgress(): void {
    if (timer !== null) {
      return;
    }
    timer = setTimeout(() => {
      timer = null;
      void askProgress();
    }, PROGRESS_DELAY_MS);
  }

  async function askProgress(): Promise<void> {
    const isCurrent = isWanted;
    const { view } = state.getState();
    const result = await transport.call('history.rows', { repository, view, from: 0, count: 0 });
    if (isCurrent() === false) {
      return;
    }
    if (result.ok === false) {
      state.setState({ failure: result.failure });
      return;
    }
    const { rowCount, isComplete, headRow, revision } = result.value;
    const summary = { rowCount, isComplete, headRow, revision };
    const previous = state.getState();
    const pages = previous.revision === summary.revision ? completePages(previous) : new Map();
    state.setState({ ...summary, pages });
    if (summary.isComplete === false) {
      followProgress();
    }
    needVisible();
  }

  /** Una pagina arrivata a metà lettura può essere parziale: va chiesta di nuovo. */
  function completePages(current: HistoryState): ReadonlyMap<number, readonly HistoryRow[]> {
    return new Map([...current.pages].filter(([, rows]) => rows.length === PAGE_ROWS));
  }

  function needVisible(): void {
    const { pages, rowCount, isComplete } = state.getState();
    const lastRow = isComplete === true ? Math.min(visible.last, rowCount - 1) : visible.last;
    for (let page = pageOf(visible.first); page <= pageOf(Math.max(0, lastRow)); page += 1) {
      if (pages.has(page) === false && requested.has(page) === false) {
        void requestPage(page);
      }
    }
  }

  function restart(view: HistoryView): void {
    isWanted = views.start();
    requested = new Set();
    // Le righe di prima restano sullo schermo finché non arrivano le nuove.
    state.setState({ view, revision: null, laneCount: 1, failure: null });
    void requestPage(pageOf(visible.first));
  }

  async function reload(): Promise<void> {
    const { view } = state.getState();
    const { first } = visible;
    const anchor = rowAt(state.getState(), first);
    if (anchor !== null) {
      const isCurrent = isWanted;
      const input = { repository, view, commit: anchor.id };
      const place = await transport.call('history.locate', input);
      if (isCurrent() === false) {
        return;
      }
      const row = place.ok === true ? place.value.row : null;
      pendingShift = row === null ? 0 : row - Math.max(0, first);
      // Nel frattempo si può aver continuato a scorrere: si parte da dove si è adesso.
      visible = { first: visible.first + pendingShift, last: visible.last + pendingShift };
    }
    restart(view);
  }

  return {
    state,
    start: () => requestPage(0),
    need: (first, last) => {
      visible = { first, last };
      needVisible();
    },
    show: (view) => {
      pendingShift = 0;
      restart(view);
    },
    reload,
    close: () => {
      isWanted = views.start();
      if (timer !== null) {
        clearTimeout(timer);
      }
    },
  };
}

function pageOf(row: number): number {
  return Math.floor(Math.max(0, row) / PAGE_ROWS);
}

/** Vero finché possono comparire altre righe. */
export function isReading({ isComplete, failure }: HistoryState): boolean {
  return isComplete === false && failure === null;
}

/** Riga già ricevuta, o `null` se sta ancora arrivando. */
export function rowAt(state: HistoryState, row: number): HistoryRow | null {
  return state.pages.get(pageOf(row))?.[row % PAGE_ROWS] ?? null;
}

/** Corsie occupate da una riga, comprese quelle delle linee che la attraversano. */
function lanesOf({ lane, edges }: HistoryRow): number {
  return 1 + Math.max(lane, ...edges.map(({ from, to }) => Math.max(from, to)));
}
