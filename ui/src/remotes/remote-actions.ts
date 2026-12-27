import { type Changing, isError } from '../changes/changing';
import { finish, move, showConflicts } from '../changes/moving';
import type { PullOutcome } from '../generated/api';
import type { Failure, Result } from '../transport/transport';
import type { WorkspaceParts } from '../workspace/workspace-state';
import { createNetwork } from './network';
import { createRemoteSettings, type RemoteSettingsActions } from './remote-settings';

const REFERENCES = { references: true, files: false };
const EVERYTHING = { references: true, files: true };

/** Ricevere e unire: come vuole la configurazione di git, o in un modo scelto apposta. */
export type Pull = 'pull.start' | 'pull.merge' | 'pull.rebase';

export interface RemoteActions extends RemoteSettingsActions {
  /** Scarica ciò che c'è di nuovo, senza unirlo. Senza un nome, dal remoto del branch corrente. */
  readonly fetch: (remote?: string) => Promise<void>;
  /** Lo stesso, ogni tanto e senza che l'utente l'abbia chiesto: non dice nulla, nemmeno se non riesce. */
  readonly fetchQuietly: () => Promise<void>;
  /** Scarica ciò che c'è di nuovo e lo unisce al branch corrente. Le modifiche locali tornano al loro posto. */
  readonly pull: (how?: Pull) => Promise<void>;
  /** Ferma ciò che passa dalla rete. */
  readonly interruptNetwork: () => Promise<void>;
  /** Racconta se da ora Talea controlla il remoto da sola. */
  readonly explainAutomaticFetch: (isOn: boolean) => void;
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

  async function pull(how: Pull = 'pull.start'): Promise<void> {
    if (changes.getState().network !== null) {
      return;
    }
    const result = await overNetwork('receive', () => call(how, { repository: repository.id }));
    if (result?.ok === true) {
      await tell(result.value);
      return;
    }
    // Ciò che è stato scaricato resta, anche se poi non si è potuto unire.
    await settle(null, EVERYTHING);
    report(result, () => pull(how));
  }

  async function tell(outcome: PullOutcome): Promise<void> {
    switch (outcome.kind) {
      case 'conflicts':
        await showConflicts(changing);
        return;
      case 'rewritten':
        await settle(null, REFERENCES);
        await askRewritten(outcome);
        return;
      case 'refused':
      case 'paused':
        await finish(changing, { ok: true, value: outcome }, { kind: 'pulled', from: '' });
        return;
      case 'done':
        await settle(null, EVERYTHING);
        changes.setState({ notice: { kind: 'pulled', outcome } });
        return;
      case 'up_to_date':
        await settle(null, REFERENCES);
        changes.setState({ notice: { kind: 'up_to_date' } });
        return;
      case 'branch_changed':
        await settle(null, EVERYTHING);
        changes.setState({ notice: { kind: 'pulled_elsewhere' } });
        return;
    }
  }

  /** Unendo tornerebbero dei commit che qualcuno ha tolto: decide l'utente. */
  async function askRewritten(outcome: Extract<PullOutcome, { kind: 'rewritten' }>): Promise<void> {
    const { from: branch, withdrawn, own } = outcome;
    const from = branch.kind === 'remote' ? `${branch.remote}/${branch.name}` : branch.name;
    const merge = async () => {
      const run = (localChanges: 'keep' | 'put_aside') =>
        call('merge.start', { repository: repository.id, branch, localChanges });
      await move(changing, run, { kind: 'merged', from });
    };
    const isReplaying = await changing.ask({
      kind: 'remote_rewritten',
      commits: withdrawn,
      own,
      merge: () => void merge(),
    });
    if (isReplaying === true) {
      await pull('pull.rebase');
    }
  }

  return {
    ...createRemoteSettings(parts, changing, fetch),
    fetch,
    pull,
    explainAutomaticFetch: (isOn) =>
      changes.setState({ notice: { kind: 'automatic_fetch', isOn } }),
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
