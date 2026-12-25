import { createStore, type StoreApi } from 'zustand/vanilla';
import type { Repository, WorkTreeStatus } from '../generated/api';
import type { Failure, Transport } from '../transport/transport';

/** Repository mostrato nella finestra. */
export type RepositoryState =
  | { readonly kind: 'none' }
  | { readonly kind: 'opening' }
  | { readonly kind: 'failed'; readonly failure: Failure }
  | { readonly kind: 'open'; readonly repository: Repository; readonly status: StatusState };

export type StatusState =
  /** Repository senza cartella di lavoro. */
  | { readonly kind: 'not_applicable' }
  | { readonly kind: 'loading' }
  | { readonly kind: 'ready'; readonly status: WorkTreeStatus }
  | { readonly kind: 'failed'; readonly failure: Failure };

export interface RepositoryActions {
  readonly open: (path: string) => Promise<void>;
  readonly refresh: () => Promise<void>;
}

export interface RepositoryStore {
  readonly state: StoreApi<RepositoryState>;
  readonly actions: RepositoryActions;
}

export function createRepositoryStore(transport: Transport): RepositoryStore {
  const state = createStore<RepositoryState>(() => ({ kind: 'none' }));
  // Conta le richieste partite: la risposta di una superata non deve coprire quella più recente.
  let latest = 0;

  async function readStatus(repository: Repository, request: number): Promise<void> {
    const show = (status: StatusState) =>
      state.setState({ kind: 'open', repository, status }, true);
    if (repository.layout.kind === 'bare') {
      show({ kind: 'not_applicable' });
      return;
    }
    const result = await transport.call('repo.status', { repository: repository.id });
    if (request !== latest) {
      return;
    }
    show(
      result.ok === true
        ? { kind: 'ready', status: result.value }
        : { kind: 'failed', failure: result.failure },
    );
  }

  async function open(path: string): Promise<void> {
    latest += 1;
    const request = latest;
    state.setState({ kind: 'opening' }, true);
    const result = await transport.call('repo.open', { path });
    if (request !== latest) {
      return;
    }
    if (result.ok === false) {
      state.setState({ kind: 'failed', failure: result.failure }, true);
      return;
    }
    const repository = result.value;
    state.setState({ kind: 'open', repository, status: { kind: 'loading' } }, true);
    await readStatus(repository, request);
  }

  async function refresh(): Promise<void> {
    const current = state.getState();
    if (current.kind !== 'open') {
      return;
    }
    latest += 1;
    await readStatus(current.repository, latest);
  }

  return { state, actions: { open, refresh } };
}
