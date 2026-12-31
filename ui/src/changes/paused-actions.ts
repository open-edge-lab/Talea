import type { Draft } from '../conflicts/draft';
import { createUnsavedCheck } from '../conflicts/unsaved';
import type {
  CommitId,
  ConflictSide,
  ConflictWriteInput,
  Editor,
  KnownEditor,
  PausedOperation,
  UndoLabel,
} from '../generated/api';
import { nameOfCommit } from '../paused/sides';
import type { Result } from '../transport/transport';
import type { WorkspaceParts } from '../workspace/workspace-state';
import { type Changing, isError } from './changing';
import { finish } from './moving';

const EVERYTHING = { references: true, files: true };
const FILES = { references: false, files: true };
const NOTHING = { references: false, files: false };

/** Un file in conflitto, come l'utente lo vuole. */
export type ComposedConflict = Omit<ConflictWriteInput, 'repository'>;

/** Azioni su un'operazione ferma a metà e sui suoi conflitti. */
export interface PausedActions {
  /** Registra ciò che è stato risolto e va avanti. */
  readonly continuePaused: () => Promise<void>;
  /** Chiede conferma, poi lascia perdere il commit su cui ci si è fermati. */
  readonly skipPaused: () => Promise<void>;
  /** Chiede conferma, poi riporta il branch a prima di cominciare. */
  readonly abandonPaused: () => Promise<void>;
  /**
   * Dove le due parti si scontrano, tiene la versione di una. Altrove restano le modifiche di tutte e due. Falso se non
   * è riuscito.
   */
  readonly chooseVersion: (path: string, side: ConflictSide) => Promise<boolean>;
  /**
   * Risolve un file con il testo composto dall'utente, che viene da una bozza. Falso se non è riuscito: il motivo è già
   * in un avviso.
   */
  readonly composeConflict: (composed: ComposedConflict, draft: Draft) => Promise<boolean>;
  /** Rimette in conflitto un file già risolto. */
  readonly reopenConflict: (path: string) => Promise<void>;
  /** Segna come risolto un file modificato a mano. */
  readonly resolveConflict: (path: string) => Promise<void>;
  /** Apre un file nell'editor dell'utente, chiedendo quale se non lo si conosce. */
  readonly editConflict: (path: string) => Promise<void>;
  /** Smette di proporre le modifiche che Talea aveva messo da parte. Restano nel loro stash. */
  readonly leaveBehind: (stash: CommitId) => Promise<void>;
}

export function createPausedActions(parts: WorkspaceParts, changing: Changing): PausedActions {
  const { transport, repository: opened, state, drafts } = parts;
  const repository = opened.id;
  const { changes, ask, call, settle } = changing;
  const leavesNothing = createUnsavedCheck(parts, ask);

  function current(): PausedOperation | null {
    const { status } = state.getState();
    return status?.kind === 'ready' ? status.value.paused : null;
  }

  async function advance(step: 'paused.continue' | 'paused.skip'): Promise<void> {
    const paused = current();
    if (paused === null || changes.getState().isResuming === true) {
      return;
    }
    if (step === 'paused.continue' && (await leavesNothing()) === false) {
      return;
    }
    const { references } = state.getState();
    const known = references.kind === 'ready' ? references.value : null;
    const change = describe(paused, (commit) => nameOfCommit(commit, known));
    changes.setState({ isResuming: true });
    const result = await call(step, { repository, paused });
    if (result?.ok === false && isError(result.failure, 'change_interrupted') === true) {
      await settle(null, EVERYTHING);
      changes.setState({ notice: { kind: 'interrupted' } });
    } else {
      await finish(changing, result, change, { isPaused: true });
    }
    changes.setState({ isResuming: false });
  }

  async function abandon(paused: PausedOperation): Promise<void> {
    const result = await call('paused.abort', { repository, paused });
    if (result?.ok === true && result.value.kind === 'blocked') {
      const { files } = result.value;
      changes.setState({ notice: { kind: 'still_paused', files, needsCommit: false } });
      return;
    }
    await settle(result, EVERYTHING);
    if (result?.ok === true && result.value.kind === 'done') {
      const isPull = paused.kind === 'work_return';
      changes.setState({ notice: { ...result.value, kind: 'abandoned', isPull } });
    }
  }

  /** Ciò che risolve un file prende il posto della sua bozza, o la salva. Il risultato si vede nell'elenco. */
  async function resolve(
    path: string,
    work: () => Promise<Result<unknown> | null>,
    draft?: Draft,
  ): Promise<boolean> {
    const result = await drafts.track(async () => {
      const answer = await work();
      if (answer?.ok === true) {
        drafts.settle(path, draft);
      }
      return answer;
    });
    await settle(result, FILES);
    return result?.ok === true;
  }

  async function edit(path: string): Promise<void> {
    const result = await call('conflict.open_editor', { repository, path });
    if (result?.ok !== false || isError(result.failure, 'editor_unknown') === false) {
      await settle(result, FILES);
      return;
    }
    const found = await transport.call('editor.list', {});
    const editors: readonly Editor[] = found.ok === true ? found.value : [];
    const confirm = async (editor: KnownEditor) => {
      const chosen = await transport.call('editor.choose', { editor });
      if (chosen.ok === false) {
        return chosen.failure;
      }
      void edit(path);
      return null;
    };
    await ask({ kind: 'editor', editors, confirm });
  }

  return {
    continuePaused: () => advance('paused.continue'),
    skipPaused: async () => {
      if ((await ask({ kind: 'skip_paused' })) === true) {
        await advance('paused.skip');
      }
    },
    abandonPaused: async () => {
      const paused = current();
      if (
        paused !== null &&
        (await ask({ kind: 'abandon_paused', paused: paused.kind })) === true
      ) {
        await abandon(paused);
      }
    },
    chooseVersion: (path, side) =>
      resolve(path, () => call('conflict.choose', { repository, path, side })),
    composeConflict: (composed, draft) =>
      resolve(composed.path, () => call('conflict.write', { repository, ...composed }), draft),
    reopenConflict: async (path) => {
      await settle(await call('conflict.reopen', { repository, path }), FILES);
    },
    resolveConflict: async (path) => {
      await resolve(path, () => call('conflict.resolve', { repository, path }));
    },
    editConflict: edit,
    leaveBehind: async (stash) => {
      await settle(await call('waiting.forget', { repository, stash }), NOTHING);
    },
  };
}

/** Come chiamare un'operazione quando si conclude. */
function describe(paused: PausedOperation, nameOf: (commit: string) => string): UndoLabel {
  switch (paused.kind) {
    case 'merge':
      return { kind: 'merged', from: paused.from ?? nameOf(paused.commit) };
    case 'rebase':
      return { kind: 'rebased', onto: nameOf(paused.onto) };
    case 'revert':
      return { kind: 'reverted', subject: '' };
    case 'cherry_pick':
    case 'apply_patches':
      return { kind: 'cherry_picked', subject: '' };
    case 'work_return':
      return { kind: 'stash_popped' };
  }
}
