import { createContext } from 'react';
import { createStore, type StoreApi } from 'zustand/vanilla';
import { between, type LineKey } from './choice';

interface ChoiceState {
  readonly chosen: ReadonlySet<LineKey>;
  /** Ultima riga toccata: da qui parte un intervallo, e qui tornano i tasti. */
  readonly current: LineKey | null;
}

/** Scelta di righe in una differenza aperta. */
export interface Choosing {
  readonly state: StoreApi<ChoiceState>;
  /** Tutte le righe cambiate, dall'alto. */
  readonly all: readonly LineKey[];
  readonly toggle: (key: LineKey) => void;
  /** Sceglie anche tutte quelle fra l'ultima toccata e questa. */
  readonly extendTo: (key: LineKey) => void;
  readonly clear: () => void;
  /** Agisce su alcune righe, anche se non sono quelle scelte. */
  readonly move: (keys: readonly LineKey[]) => void;
  /** Manca per ciò che è in stage: si può solo togliere da lì. */
  readonly discard: ((keys: readonly LineKey[]) => void) | null;
}

/** Vuoto per le differenze che si possono solo guardare. */
export const ChoosingContext = createContext<Choosing | null>(null);

export function createChoosing(
  all: readonly LineKey[],
  actions: Pick<Choosing, 'move' | 'discard'>,
): Choosing {
  const nothing = { chosen: new Set<LineKey>(), current: all[0] ?? null };
  const state = createStore<ChoiceState>(() => nothing);
  return {
    ...actions,
    state,
    all,
    toggle: (current) => {
      const chosen = new Set(state.getState().chosen);
      if (chosen.delete(current) === false) {
        chosen.add(current);
      }
      state.setState({ chosen, current });
    },
    extendTo: (key) => {
      const { chosen, current } = state.getState();
      state.setState({
        chosen: new Set([...chosen, ...between(all, current ?? key, key)]),
        current: key,
      });
    },
    clear: () => state.setState({ chosen: new Set() }),
  };
}
