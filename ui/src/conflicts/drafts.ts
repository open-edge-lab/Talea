import { useMemo } from 'react';
import { useStore } from 'zustand';
import { createStore, type StoreApi } from 'zustand/vanilla';
import type { ConflictPart, ConflictSource } from '../generated/api';
import { useWorkspace } from '../workspace/context';
import { type Draft, EMPTY_DRAFT } from './draft';

/** Decisioni prese su certe versioni di un file, e quelle a cui si può tornare. */
interface DraftHistory {
  readonly source: ConflictSource;
  readonly parts: readonly ConflictPart[];
  readonly past: readonly Draft[];
  readonly now: Draft;
  readonly future: readonly Draft[];
  readonly writing: Writing | null;
  /** Bozza di quando il file è stato risolto l'ultima volta: fino a lì non manca nulla. */
  readonly settled: Draft;
}

/** Dove si sta scrivendo, da quando, e quante righe ci sono. */
export interface Writing {
  readonly part: number;
  readonly at: number;
  readonly lines: number;
}

/** Per nome del file, una per ogni gruppo di versioni: l'ultima è quella che si sta guardando. */
type Histories = ReadonlyMap<string, readonly DraftHistory[]>;

/** Bozze di un repository. Restano finché Talea è aperta, anche andando a guardare altro. */
export interface DraftsStore {
  readonly state: StoreApi<Histories>;
  /**
   * Riprende la bozza di queste versioni, o ne comincia una.
   *
   * Restituisce i pezzi su cui vale: chi le rilegge può trovarle divise in un altro modo, se il confronto ci mette
   * troppo, e ciò che si è già deciso finirebbe nel pezzo sbagliato.
   */
  readonly open: (
    path: string,
    source: ConflictSource,
    parts: readonly ConflictPart[],
  ) => readonly ConflictPart[];
  /** Il file è stato risolto: con questa bozza, o scegliendo altro al posto di quella di adesso. */
  readonly settle: (path: string, draft?: Draft) => void;
  /** Un lavoro che può risolvere un file. Finché non ha finito non si sa se manca qualcosa. */
  readonly track: <T>(work: () => Promise<T>) => Promise<T>;
  /** Aspetta i lavori di {@link track}. */
  readonly whenTracked: () => Promise<void>;
  /** File in cui si è deciso o scritto qualcosa che non è ancora stato salvato, e con quali versioni. */
  readonly unsaved: () => readonly UnsavedDraft[];
}

export interface UnsavedDraft {
  readonly path: string;
  readonly source: ConflictSource;
}

export interface DraftActions {
  /** La bozza di adesso, che può essere più nuova di quella disegnata. */
  readonly read: () => Draft;
  /** Con `writing`, ciò che si scrive senza fermarsi si annulla tutto insieme. */
  readonly change: (update: (draft: Draft) => Draft, writing?: Writing) => void;
  /** Bozza a cui si è tornati, o `null` se non c'era nulla prima. */
  readonly undo: () => Draft | null;
  readonly redo: () => Draft | null;
}

/** Passi che si possono annullare: ognuno può contenere un pezzo di file intero. */
const MOST_STEPS = 300;
/** Bozze dello stesso file che si ricordano: in un rebase può essere in conflitto a ogni commit. */
const MOST_SOURCES = 5;
/** Chi smette di scrivere per più di così ha finito un pensiero. */
const PAUSE_MS = 1000;

export function createDraftsStore(): DraftsStore {
  const state = createStore<Histories>(() => new Map());
  const tracked = new Set<Promise<unknown>>();
  return {
    state,
    open: (path, source, parts) => {
      const known = state.getState().get(path) ?? [];
      const history = find(known, source) ?? start(source, parts);
      if (known.at(-1) !== history) {
        const others = known.filter((other) => other !== history);
        put(state, path, [...others, history].slice(-MOST_SOURCES));
      }
      return history.parts;
    },
    settle: (path, draft) => {
      const known = state.getState().get(path) ?? [];
      const last = known.at(-1);
      if (last !== undefined) {
        put(state, path, [...known.slice(0, -1), { ...last, settled: draft ?? last.now }]);
      }
    },
    track: async (work) => {
      const running = work();
      tracked.add(running);
      try {
        return await running;
      } finally {
        tracked.delete(running);
      }
    },
    whenTracked: async () => {
      await Promise.allSettled(tracked);
    },
    unsaved: () =>
      [...state.getState()].flatMap(([path, known]) => {
        const last = known.at(-1);
        const isSaved = last === undefined || last.now === last.settled || last.now.size === 0;
        return isSaved === true ? [] : [{ path, source: last.source }];
      }),
  };
}

/** Bozza di un file, che si ritrova riaprendolo. */
export function useDraft(path: string, source: ConflictSource): readonly [Draft, DraftActions] {
  const { drafts } = useWorkspace().store;
  const draft = useStore(
    drafts.state,
    (all) => find(all.get(path) ?? [], source)?.now ?? EMPTY_DRAFT,
  );
  const actions = useMemo(() => createDraftActions(drafts, path, source), [drafts, path, source]);
  return [draft, actions];
}

/** Vero se di quel file c'è una bozza che non è ancora stata salvata. */
export function useIsUnsaved(path: string): boolean {
  const { drafts } = useWorkspace().store;
  return useStore(drafts.state, () => drafts.unsaved().some((draft) => draft.path === path));
}

export function createDraftActions(
  { state }: DraftsStore,
  path: string,
  source: ConflictSource,
): DraftActions {
  const read = () => find(state.getState().get(path) ?? [], source);
  /** Cambia la bozza, se è ancora aperta. Restituisce quella nuova, o `null` se resta com'è. */
  const update = (change: (history: DraftHistory) => Partial<DraftHistory> | null) => {
    const history = read();
    const changed = history === undefined ? null : change(history);
    if (history === undefined || changed === null) {
      return null;
    }
    const next = { ...history, writing: null, ...changed };
    const known = state.getState().get(path) ?? [];
    put(
      state,
      path,
      known.map((other) => (other === history ? next : other)),
    );
    return next.now;
  };
  return {
    read: () => read()?.now ?? EMPTY_DRAFT,
    change: (decide, writing) => {
      update(({ past, now, writing: last }) => {
        const next = decide(now);
        const isSameRun = isGoingOn(last, writing);
        return next === now
          ? null
          : {
              past: isSameRun === true ? past : [...past, now].slice(-MOST_STEPS),
              now: next,
              future: [],
              writing: writing ?? null,
            };
      });
    },
    undo: () =>
      update(({ past, now, future }) => {
        const previous = past.at(-1);
        return previous === undefined
          ? null
          : { past: past.slice(0, -1), now: previous, future: [now, ...future] };
      }),
    redo: () =>
      update(({ past, now, future }) => {
        const [next, ...rest] = future;
        return next === undefined ? null : { past: [...past, now], now: next, future: rest };
      }),
  };
}

/** Vero se si sta ancora scrivendo la stessa riga. */
function isGoingOn(last: Writing | null, next: Writing | undefined): boolean {
  return (
    last !== null &&
    next !== undefined &&
    last.part === next.part &&
    last.lines === next.lines &&
    next.at - last.at < PAUSE_MS
  );
}

function find(known: readonly DraftHistory[], source: ConflictSource): DraftHistory | undefined {
  return known.find((history) => history.source === source);
}

function start(source: ConflictSource, parts: readonly ConflictPart[]): DraftHistory {
  return {
    source,
    parts,
    past: [],
    now: EMPTY_DRAFT,
    future: [],
    writing: null,
    settled: EMPTY_DRAFT,
  };
}

function put(state: StoreApi<Histories>, path: string, histories: readonly DraftHistory[]): void {
  state.setState(new Map(state.getState()).set(path, histories), true);
}
