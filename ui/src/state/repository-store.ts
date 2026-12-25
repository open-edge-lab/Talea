import { createStore, type StoreApi } from 'zustand/vanilla';
import type { Repository } from '../generated/api';
import type { Failure, Transport } from '../transport/transport';
import { keepWatching } from '../workspace/keep-watching';
import { createWorkspaceStore, type WorkspaceStore } from '../workspace/workspace-store';
import { createLatest } from './latest';

/** Righe che servono di sicuro, qualunque sia l'altezza della finestra. */
const FIRST_ROWS = 40;

export interface OpenRepository {
  readonly repository: Repository;
  readonly store: WorkspaceStore;
}

/** Tentativo di aprire un repository. */
export type OpeningState =
  | { readonly kind: 'idle' }
  | { readonly kind: 'opening' }
  | { readonly kind: 'failed'; readonly failure: Failure };

export interface RepositoryState {
  /** Repository mostrato: resta utilizzabile mentre se ne apre un altro. */
  readonly current: OpenRepository | null;
  readonly opening: OpeningState;
}

export interface RepositoryStore {
  readonly state: StoreApi<RepositoryState>;
  /** Vero se è stato aperto. */
  readonly open: (path: string) => Promise<boolean>;
}

export function createRepositoryStore(transport: Transport): RepositoryStore {
  const state = createStore<RepositoryState>(() => ({ current: null, opening: { kind: 'idle' } }));
  const attempts = createLatest();
  let stopWatching = () => {};

  async function open(path: string): Promise<boolean> {
    const isCurrent = attempts.start();
    state.setState({ opening: { kind: 'opening' } });
    const result = await transport.call('repo.open', { path });
    if (isCurrent() === false) {
      return false;
    }
    if (result.ok === false) {
      state.setState({ opening: { kind: 'failed', failure: result.failure } });
      return false;
    }
    const repository = result.value;
    const store = createWorkspaceStore(transport, repository);
    stopWatching();
    state.getState().current?.store.actions.close();
    // Prima di costruire la schermata, che richiede più tempo della risposta.
    store.history.need(0, FIRST_ROWS);
    void store.actions.refresh();
    state.setState({ current: { repository, store }, opening: { kind: 'idle' } });
    stopWatching = keepWatching(transport, repository.id, (change) => {
      void store.actions.refresh(change);
    });
    return true;
  }

  return { state, open };
}
