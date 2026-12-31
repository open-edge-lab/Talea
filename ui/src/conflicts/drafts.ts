import { useMemo } from 'react';
import { useStore } from 'zustand';
import { createStore, type StoreApi } from 'zustand/vanilla';
import type { ConflictPart } from '../generated/api';
import { isSame } from '../state/use-loaded';
import { useWorkspace } from '../workspace/context';
import { type Draft, EMPTY_DRAFT } from './draft';

/** Decisioni prese su un file, e quelle a cui si può tornare. */
interface DraftHistory {
  /** Valgono solo per questi pezzi: con altre versioni si ricomincia. */
  readonly parts: readonly ConflictPart[];
  readonly past: readonly Draft[];
  readonly now: Draft;
  readonly future: readonly Draft[];
  readonly writing: Writing | null;
}

/** Dove si sta scrivendo, da quando, e quante righe ci sono. */
export interface Writing {
  readonly part: number;
  readonly at: number;
  readonly lines: number;
}

/** Per nome del file. Restano finché il repository è aperto, anche andando a guardare altro. */
export type DraftsStore = StoreApi<ReadonlyMap<string, DraftHistory>>;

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
/** Chi smette di scrivere per più di così ha finito un pensiero. */
const PAUSE_MS = 1000;

export function createDraftsStore(): DraftsStore {
  return createStore<ReadonlyMap<string, DraftHistory>>(() => new Map());
}

/** Bozza di un file, che si ritrova riaprendolo. */
export function useDraft(
  path: string,
  parts: readonly ConflictPart[],
): readonly [Draft, DraftActions] {
  const { drafts } = useWorkspace().store;
  const known = useStore(drafts, (all) => all.get(path));
  const history = useMemo(() => historyFor(known, parts), [known, parts]);
  const actions = useMemo(() => createDraftActions(drafts, path, parts), [drafts, path, parts]);
  return [history.now, actions];
}

export function createDraftActions(
  drafts: DraftsStore,
  path: string,
  parts: readonly ConflictPart[],
): DraftActions {
  const read = () => historyFor(drafts.getState().get(path), parts);
  const remember = (next: Omit<DraftHistory, 'parts'>): Draft => {
    drafts.setState(new Map(drafts.getState()).set(path, { ...next, parts }), true);
    return next.now;
  };
  return {
    read: () => read().now,
    change: (update, writing) => {
      const { past, now, writing: last } = read();
      const next = update(now);
      if (next !== now) {
        const isSameRun = isGoingOn(last, writing) === true;
        remember({
          past: isSameRun === true ? past : [...past, now].slice(-MOST_STEPS),
          now: next,
          future: [],
          writing: writing ?? null,
        });
      }
    },
    undo: () => {
      const { past, now, future } = read();
      const previous = past.at(-1);
      return previous === undefined
        ? null
        : remember({
            past: past.slice(0, -1),
            now: previous,
            future: [now, ...future],
            writing: null,
          });
    },
    redo: () => {
      const { past, now, future } = read();
      const [next, ...rest] = future;
      return next === undefined
        ? null
        : remember({ past: [...past, now], now: next, future: rest, writing: null });
    },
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

function historyFor(known: DraftHistory | undefined, parts: readonly ConflictPart[]): DraftHistory {
  return known !== undefined && (known.parts === parts || isSame(known.parts, parts) === true)
    ? known
    : { parts, past: [], now: EMPTY_DRAFT, future: [], writing: null };
}
