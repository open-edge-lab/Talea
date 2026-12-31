import type { StoreApi } from 'zustand/vanilla';
import type {
  CommitId,
  IdentityScope,
  Program,
  RepositoryChange,
  UndoLabel,
} from '../generated/api';
import { canCommit } from '../paused/can-commit';
import type { Question, WrittenIdentity } from '../questions/question';
import type { Failure, InputOf, OperationName, OutputOf, Result } from '../transport/transport';
import type { WorkspaceParts } from '../workspace/workspace-state';
import type { ChangesState } from './changes-state';
import { createProgress } from './progress';

/** Ciò che serve alle azioni che modificano il repository. */
export interface Changing {
  readonly changes: StoreApi<ChangesState>;
  /** Fa una domanda. È vera se l'utente ha accettato e ciò che ha deciso è riuscito. */
  readonly ask: (question: Question) => Promise<boolean>;
  /**
   * Chiama un'operazione che modifica il repository, chiedendo prima ciò che manca: se l'utente si fida
   * dei programmi del repository, e come si chiama. `null` se preferisce lasciar perdere.
   */
  readonly call: <N extends OperationName>(
    name: N,
    input: InputOf<N>,
  ) => Promise<Result<OutputOf<N>> | null>;
  /** Rilegge il repository dopo una modifica. Se è riuscita, di `change` propone il ritorno. */
  readonly settle: (
    result: Result<unknown> | null,
    refresh: RepositoryChange,
    change?: UndoLabel,
  ) => Promise<void>;
  /** Mostra le modifiche locali, dove si trovano i conflitti da risolvere. */
  readonly showConflictList: () => void;
  /** Vero se c'è un'operazione ferma a metà. */
  readonly isPaused: () => boolean;
  /** Vero se si può creare un commit senza concludere un'operazione in pausa. */
  readonly canCommit: () => boolean;
}

export interface ChangingParts extends WorkspaceParts {
  readonly refresh: (change: RepositoryChange) => Promise<void>;
  readonly trust: (programs: readonly Program[]) => Promise<Failure | null>;
  readonly showConflictList: () => void;
  /** Porta il grafo all'ultimo commit di una richiesta di unione. */
  readonly showHead: (commit: CommitId) => Promise<void>;
  /** Smette di raccontare una richiesta. */
  readonly closeRequest: () => void;
}

/** Lo mostrano già da sole, nel loro riquadro. */
const WITH_PROGRESS: ReadonlySet<OperationName> = new Set([
  'commit.create',
  'commit.amend',
  'paused.continue',
  'paused.skip',
  'remote.fetch',
  'pull.start',
  'pull.merge',
  'pull.rebase',
  'push.branch',
  'push.publish',
  'push.overwrite',
  'push.tag',
  'push.delete_branch',
  'push.delete_tag',
  'change_request.check_out',
  'change_request.fetch',
]);

export function createChanging(parts: ChangingParts, changes: StoreApi<ChangesState>): Changing {
  const { transport, repository } = parts;
  const showProgress = createProgress(changes);
  let asked = 0;

  function ask(question: Question): Promise<boolean> {
    // Una domanda nuova prende il posto di quella rimasta aperta, che vale come rifiutata.
    changes.getState().question?.close(false);
    return new Promise((resolve) => {
      const close = (isDone: boolean) => {
        // Nel frattempo può essercene un'altra.
        if (changes.getState().question === open) {
          changes.setState({ question: null });
        }
        resolve(isDone);
      };
      asked += 1;
      const open = { id: asked, question, close };
      changes.setState({ question: open });
    });
  }

  /** Mostra i programmi del repository e chiede se possono partire. */
  async function askTrust(areChanged = false): Promise<boolean> {
    const read = await transport.call('repo.programs', { repository: repository.id, paths: [] });
    if (read.ok === false) {
      changes.setState({ notice: { kind: 'failed', failure: read.failure } });
      return false;
    }
    const { programs } = read.value;
    const seen = { isOutdated: false };
    const confirm = async () => {
      const failure = await parts.trust(programs);
      seen.isOutdated = isError(failure, 'programs_changed');
      // Se sono cambiati si ripete la domanda con quelli nuovi, invece di mostrare un errore.
      return seen.isOutdated === true ? null : failure;
    };
    const isDone = await ask({ kind: 'trust', programs, areChanged, confirm });
    return seen.isOutdated === true ? askTrust(true) : isDone;
  }

  /** Chiede nome ed email, che finiscono in ogni commit. */
  async function askIdentity(): Promise<boolean> {
    const read = await transport.call('identity.read', { repository: repository.id });
    const known = read.ok === true ? read.value : { name: null, email: null };
    const confirm = async (identity: WrittenIdentity, scope: IdentityScope) => {
      const saved = await call('identity.save', { repository: repository.id, identity, scope });
      return saved?.ok === false ? saved.failure : null;
    };
    return ask({ kind: 'identity', known, confirm });
  }

  async function call<N extends OperationName>(
    name: N,
    input: InputOf<N>,
  ): Promise<Result<OutputOf<N>> | null> {
    const work = () => transport.call(name, input);
    const result = await (WITH_PROGRESS.has(name) === true ? work() : showProgress(work));
    if (result.ok === true) {
      return result;
    }
    if (isError(result.failure, 'programs_not_trusted') === true) {
      return (await askTrust()) === true ? call(name, input) : null;
    }
    if (isError(result.failure, 'identity_unknown') === true) {
      return (await askIdentity()) === true ? call(name, input) : null;
    }
    return result;
  }

  return {
    changes,
    ask,
    call,
    showConflictList: parts.showConflictList,
    isPaused: () => {
      const { status } = parts.state.getState();
      return status?.kind === 'ready' && status.value.paused !== null;
    },
    canCommit: () => {
      const { status } = parts.state.getState();
      return status?.kind === 'ready' && canCommit(status.value);
    },
    settle: async (result, refresh, change) => {
      if (result?.ok === false) {
        changes.setState({ notice: { kind: 'failed', failure: result.failure } });
      }
      // Anche dopo un errore: di solito vuol dire che qualcosa è diverso da ciò che si vede.
      await showProgress(() => parts.refresh(refresh));
      if (result?.ok === true && change !== undefined) {
        changes.setState({ notice: { kind: 'done', change } });
      }
    },
  };
}

/** Vero se il motore ha rifiutato proprio per quel motivo. */
export function isError(failure: Failure | null, code: string): boolean {
  return failure?.kind === 'engine' && failure.error.code === code;
}
