import { type Changing, isError } from '../changes/changing';
import type { Failure, Result } from '../transport/transport';
import type { WorkspaceParts } from '../workspace/workspace-state';
import { createNetwork } from './network';

const REFERENCES = { references: true, files: false };

export interface RemoteActions {
  /** Scarica ciò che c'è di nuovo, senza unirlo. Senza un nome, dal remoto del branch corrente. */
  readonly fetch: (remote?: string) => Promise<void>;
  /** Lo stesso, ogni tanto e senza che l'utente l'abbia chiesto: non dice nulla, nemmeno se non riesce. */
  readonly fetchQuietly: () => Promise<void>;
  /** Ferma ciò che passa dalla rete. */
  readonly interruptNetwork: () => Promise<void>;
}

export function createRemoteActions(parts: WorkspaceParts, changing: Changing): RemoteActions {
  const { transport, repository } = parts;
  const { changes, call, settle } = changing;
  const overNetwork = createNetwork(parts, changing);

  /** Racconta un fallimento, e propone di riprovare. Vero se è riuscita. */
  function report<T>(result: Result<T> | null, retry: () => Promise<void>): boolean {
    if (result?.ok === false) {
      const { failure } = result;
      const isInterrupted = isError(failure, 'change_interrupted') === true;
      changes.setState({
        notice: isInterrupted
          ? { kind: 'network_interrupted' }
          : { kind: 'network_failed', failure, retry },
      });
    }
    return result?.ok === true;
  }

  async function fetch(remote?: string): Promise<void> {
    if (changes.getState().network !== null) {
      return;
    }
    const input = { repository: repository.id, remote: remote ?? null, isAutomatic: false };
    const result = await overNetwork('receive', () => call('remote.fetch', input));
    if (report(result, () => fetch(remote)) === true) {
      await settle(result, REFERENCES);
      changes.setState({ notice: { kind: 'fetched' } });
    }
  }

  return {
    fetch,
    fetchQuietly: async () => {
      const input = { repository: repository.id, remote: null, isAutomatic: true };
      await transport.call('remote.fetch', input);
    },
    interruptNetwork: async () => {
      const stopped = await transport.call('network.interrupt', { repository: repository.id });
      if (stopped.ok === false) {
        const failure: Failure = stopped.failure;
        changes.setState({ notice: { kind: 'failed', failure } });
      }
    },
  };
}
