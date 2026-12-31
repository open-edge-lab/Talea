import { createStore, type StoreApi } from 'zustand/vanilla';
import { createDraftsStore, type DraftsStore } from '../conflicts/drafts';
import type { Repository } from '../generated/api';
import type { Failure, Transport } from '../transport/transport';
import { keepWatching } from '../workspace/keep-watching';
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
  /** Vero se in uno dei repository aperti c'è una bozza che chiudendo Talea si perderebbe. */
  readonly hasUnsaved: StoreApi<boolean>;
  /** Vero se è stato aperto. */
  readonly open: (path: string) => Promise<boolean>;
}

export function createRepositoryStore(transport: Transport): RepositoryStore {
  const state = createStore<RepositoryState>(() => ({ current: null, opening: { kind: 'idle' } }));
  const hasUnsaved = createStore<boolean>(() => false);
  const attempts = createLatest();
  /** Per cartella git: aprendo un altro repository ciò che si stava scrivendo non si perde. */
  const drafts = new Map<string, DraftsStore>();
  let stopWatching = () => {};

  function draftsOf({ layout }: Repository): DraftsStore {
    const known = drafts.get(layout.gitDir);
    if (known !== undefined) {
      return known;
    }
    const started = createDraftsStore();
    drafts.set(layout.gitDir, started);
    started.state.subscribe(() => {
      hasUnsaved.setState(
        [...drafts.values()].some((store) => store.unsaved().length > 0),
        true,
      );
    });
    return started;
  }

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
    const store = createWorkspaceStore(transport, repository, draftsOf(repository));
    stopWatching();
    state.getState().current?.store.actions.close();
    // Prima di costruire la schermata, che richiede più tempo della risposta.
    void store.actions.start();
    state.setState({ current: { repository, store }, opening: { kind: 'idle' } });
    stopWatching = keepWatching(transport, repository.id, (change) => {
      void store.actions.refresh(change);
    });
    return true;
  }

  return { state, hasUnsaved, open };
}
