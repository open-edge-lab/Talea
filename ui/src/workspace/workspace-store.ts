import { createStore, type StoreApi } from 'zustand/vanilla';
import type { Repository } from '../generated/api';
import { createHistoryStore, type HistoryStore } from '../history/history-store';
import { createLatest } from '../state/latest';
import { settled } from '../state/loadable';
import { isSame } from '../state/use-loaded';
import type { Transport } from '../transport/transport';
import { countChanges } from './files';
import { createPlacement } from './placement';
import { createSelectionActions, type SelectionActions } from './selection-actions';
import { createViewActions, type ViewActions } from './view-actions';
import { initialState, type WorkspaceParts, type WorkspaceState } from './workspace-state';

export interface WorkspaceActions extends ViewActions, SelectionActions {
  /** Rilegge file e riferimenti; la storia segue da sola se è cambiata. */
  readonly refresh: () => Promise<void>;
  readonly close: () => void;
}

/** Stato della schermata di un repository aperto. */
export interface WorkspaceStore {
  readonly state: StoreApi<WorkspaceState>;
  readonly history: HistoryStore;
  readonly actions: WorkspaceActions;
}

export function createWorkspaceStore(transport: Transport, repository: Repository): WorkspaceStore {
  const history = createHistoryStore(transport, repository.id);
  const state = createStore<WorkspaceState>(() => initialState(repository));
  const parts: WorkspaceParts = { transport, repository, state, history };
  const placement = createPlacement(parts);
  const view = createViewActions(parts, placement);
  const selection = createSelectionActions(parts, placement, view);
  const refreshes = createLatest();

  async function refresh(): Promise<void> {
    const isCurrent = refreshes.start();
    await Promise.all([readStatus(isCurrent), readReferences(isCurrent)]);
    if (isCurrent() === true) {
      state.setState({ refreshes: state.getState().refreshes + 1 });
      if (state.getState().selection.kind === 'none') {
        selectStart();
      }
    }
  }

  async function readStatus(isCurrent: () => boolean): Promise<void> {
    if (state.getState().status === null) {
      return;
    }
    const status = settled(await transport.call('repo.status', { repository: repository.id }));
    if (isCurrent() === true && isSame(state.getState().status, status) === false) {
      state.setState({ status });
    }
  }

  async function readReferences(isCurrent: () => boolean): Promise<void> {
    const references = settled(await transport.call('refs.list', { repository: repository.id }));
    const previous = state.getState().references;
    if (isCurrent() === false || isSame(previous, references) === true) {
      return;
    }
    state.setState({ references });
    if (references.kind === 'ready') {
      if (previous.kind === 'ready') {
        history.reload();
        void placement.placeAgain({ isRevealed: false });
      }
      void readDistances();
    }
  }

  async function readDistances(): Promise<void> {
    const result = await transport.call('refs.distances', { repository: repository.id });
    if (result.ok === true) {
      const distances = new Map(result.value.map((distance) => [distance.branch, distance]));
      state.setState({ distances });
    }
  }

  /** All'apertura si parte da ciò su cui si sta lavorando. */
  function selectStart(): void {
    const { status, references } = state.getState();
    if (status?.kind === 'ready' && countChanges(status.value) > 0) {
      selection.selectChanges();
    } else if (references.kind === 'ready' && references.value.head.kind !== 'unborn') {
      void selection.goTo(references.value.head.commit);
    }
  }

  return {
    state,
    history,
    actions: {
      ...view,
      ...selection,
      refresh,
      close: () => {
        refreshes.start();
        placement.close();
        history.close();
      },
    },
  };
}
