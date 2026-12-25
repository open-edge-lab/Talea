import { createStore, type StoreApi } from 'zustand/vanilla';
import type { Repository } from '../generated/api';
import type { Failure, Transport } from '../transport/transport';
import { createWorkspaceStore, type WorkspaceStore } from '../workspace/workspace-store';
import { createLatest } from './latest';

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
    state.getState().current?.store.actions.close();
    state.setState({ current: { repository, store }, opening: { kind: 'idle' } });
    void store.actions.refresh();
    return true;
  }

  return { state, open };
}
