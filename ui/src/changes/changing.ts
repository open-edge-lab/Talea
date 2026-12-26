import type { StoreApi } from 'zustand/vanilla';
import type { Program, RepositoryChange, UndoLabel } from '../generated/api';
import type { Question } from '../questions/question';
import type { Failure, InputOf, OperationName, OutputOf, Result } from '../transport/transport';
import type { WorkspaceParts } from '../workspace/workspace-state';
import type { ChangesState } from './changes-state';

/** Ciò che serve alle azioni che modificano il repository. */
export interface Changing {
  readonly changes: StoreApi<ChangesState>;
  /** Fa una domanda. È vera se l'utente ha accettato e ciò che ha deciso è riuscito. */
  readonly ask: (question: Question) => Promise<boolean>;
  /**
   * Chiama un'operazione che modifica il repository. Se questo ha dei programmi suoi, la prima volta
   * chiede all'utente se si fida; `null` se preferisce di no.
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
}

export interface ChangingParts extends WorkspaceParts {
  readonly refresh: (change: RepositoryChange) => Promise<void>;
  readonly trust: (programs: readonly Program[]) => Promise<Failure | null>;
}

export function createChanging(parts: ChangingParts, changes: StoreApi<ChangesState>): Changing {
  const { transport, repository } = parts;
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

  return {
    changes,
    ask,
    call: async (name, input) => {
      const result = await transport.call(name, input);
      if (result.ok === true || isError(result.failure, 'programs_not_trusted') === false) {
        return result;
      }
      return (await askTrust()) === true ? transport.call(name, input) : null;
    },
    settle: async (result, refresh, change) => {
      if (result?.ok === false) {
        changes.setState({ notice: { kind: 'failed', failure: result.failure } });
      }
      // Anche dopo un errore: di solito vuol dire che qualcosa è diverso da ciò che si vede.
      await parts.refresh(refresh);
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
