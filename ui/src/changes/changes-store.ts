import { createStore, type StoreApi } from 'zustand/vanilla';
import { createRemoteActions, type RemoteActions } from '../remotes/remote-actions';
import { createReadingRequests, type ReadingRequests } from '../requests/reading-actions';
import { createWritingRequests, type WritingRequests } from '../requests/writing-actions';
import type { Failure } from '../transport/transport';
import { type BranchActions, createBranchActions } from './branch-actions';
import { type ChangesState, INITIAL_CHANGES } from './changes-state';
import { type ChangingParts, createChanging } from './changing';
import { type CommitActions, createCommitActions } from './commit-actions';
import { createFileActions, type FileActions } from './file-actions';
import { createHistoryActions, type HistoryActions } from './history-actions';
import { createLineActions, type LineActions } from './line-actions';
import { createPausedActions, type PausedActions } from './paused-actions';
import { createStashActions, type StashActions } from './stash-actions';
import { createWorkTreeActions, type WorkTreeActions } from './work-tree-actions';

export interface ChangesActions
  extends FileActions,
    LineActions,
    CommitActions,
    BranchActions,
    HistoryActions,
    PausedActions,
    StashActions,
    WorkTreeActions,
    RemoteActions,
    ReadingRequests,
    WritingRequests {
  /** Rilegge che cosa si può annullare, e se sono rimaste indietro delle modifiche. */
  readonly readPast: () => Promise<void>;
  readonly closeNotice: () => void;
  /** Mostra un fallimento che altrimenti nessuno leggerebbe. */
  readonly report: (failure: Failure) => void;
  /** Un branch è stato lasciato su un altro, ma nessuno dei due è quello corrente. */
  readonly explainDragging: () => void;
}

/** Modifiche al repository aperto: quelle in corso e quelle appena fatte. */
export interface ChangesStore {
  readonly state: StoreApi<ChangesState>;
  readonly actions: ChangesActions;
}

export function createChangesStore(parts: ChangingParts): ChangesStore {
  const { transport, repository } = parts;
  const state = createStore<ChangesState>(() => INITIAL_CHANGES);
  const changing = createChanging(parts, state);
  const remotes = createRemoteActions(parts, changing);
  const reading = createReadingRequests(parts, changing);
  return {
    state,
    actions: {
      ...createFileActions(parts, changing),
      ...createLineActions(parts, changing),
      ...createCommitActions(parts, changing),
      ...createBranchActions(parts, changing),
      ...createHistoryActions(parts, changing),
      ...createPausedActions(parts, changing),
      ...createStashActions(parts, changing),
      ...createWorkTreeActions(parts, changing),
      ...remotes,
      ...reading,
      ...createWritingRequests(parts, changing, { reading, send: remotes.sendCurrent }),
      readPast: async () => {
        const [undo, waiting] = await Promise.all([
          transport.call('undo.next', { repository: repository.id }),
          transport.call('waiting.read', { repository: repository.id }),
        ]);
        state.setState({
          ...(undo.ok === true && { undo: undo.value }),
          ...(waiting.ok === true && { waiting: waiting.value }),
        });
      },
      closeNotice: () => state.setState({ notice: null }),
      report: (failure) => state.setState({ notice: { kind: 'failed', failure } }),
      explainDragging: () => state.setState({ notice: { kind: 'drag_hint' } }),
    },
  };
}
