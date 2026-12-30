import { type Changing, type ChangingParts, isError } from '../changes/changing';
import { finish, move, showConflicts } from '../changes/moving';
import type { PullOutcome } from '../generated/api';
import type { Failure } from '../transport/transport';
import { createNetwork, type NetworkButton } from './network';
import { createPushActions, type PushActions } from './push-actions';
import { createRemoteSettings, type RemoteSettingsActions } from './remote-settings';

const REFERENCES = { references: true, files: false };
const EVERYTHING = { references: true, files: true };

/** Ricevere e unire: come vuole la configurazione di git, o in un modo scelto apposta. */
export type Pull = 'pull.start' | 'pull.merge' | 'pull.rebase';

export interface RemoteActions extends RemoteSettingsActions, PushActions {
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

export function createRemoteActions(parts: ChangingParts, changing: Changing): RemoteActions {
  const { transport, repository } = parts;
  const { changes, call, settle } = changing;
  const overNetwork = createNetwork(parts, changing);

  /** Racconta un fallimento, e propone di riprovare. Niente se l'utente ha preferito lasciar perdere. */
  function explain(
    failure: Failure | null,
    retry: () => Promise<void>,
    button: NetworkButton = 'receive',
  ): void {
    if (failure !== null) {
      const isInterrupted = isError(failure, 'change_interrupted') === true;
      changes.setState({
        notice: isInterrupted
          ? { kind: 'network_interrupted', button }
          : { kind: 'network_failed', failure, retry },
      });
    }
  }

  async function fetch(remote?: string): Promise<void> {
    if (changes.getState().network !== null) {
      return;
    }
    const input = { repository: repository.id, remote: remote ?? null, isAutomatic: false };
    const result = await overNetwork('receive', () => call('remote.fetch', input));
    if (result?.ok === true) {
      await settle(result, REFERENCES);
      changes.setState({ notice: { kind: 'fetched' } });
    } else {
      explain(result?.failure ?? null, () => fetch(remote));
    }
  }

  /** Non disturba: se non riesce, o se il posto è occupato, ci si riproverà. */
  async function fetchQuietly(): Promise<void> {
    const input = { repository: repository.id, remote: null, isAutomatic: true };
    const result = await transport.call('remote.fetch', input);
    if (result.ok === true && result.value === 'done') {
      // Può essere arrivato solo un branch che qui non si può scaricare: sul disco non cambia nulla.
      await parts.refresh(REFERENCES);
    }
  }

  /** Vero se ora il branch contiene tutto ciò che c'è nel remoto. */
  async function receive(how: Pull = 'pull.start'): Promise<boolean> {
    if (changes.getState().network !== null) {
      return false;
    }
    const result = await overNetwork('receive', () => call(how, { repository: repository.id }));
    if (result?.ok === true) {
      // Per non far aspettare è arrivato solo il branch che si segue: adesso tocca agli altri, e ai tag.
      void fetchQuietly();
      await tell(result.value);
      return result.value.kind === 'done' || result.value.kind === 'up_to_date';
    }
    // Ciò che è stato scaricato resta, anche se poi non si è potuto unire.
    await settle(null, EVERYTHING);
    explain(result?.failure ?? null, () => pull(how));
    return false;
  }

  async function pull(how?: Pull): Promise<void> {
    await receive(how);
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

  const settings = createRemoteSettings(parts, changing, fetch);
  const pushing = createPushActions(parts, changing, {
    overNetwork,
    explain: (failure, retry) => explain(failure, retry, 'send'),
    pull: receive,
    addRemote: settings.addRemote,
  });

  return {
    ...settings,
    ...pushing,
    fetch,
    pull,
    explainAutomaticFetch: (isOn) =>
      changes.setState({ notice: { kind: 'automatic_fetch', isOn } }),
    fetchQuietly,
    interruptNetwork: async () => {
      const stopped = await transport.call('network.interrupt', { repository: repository.id });
      if (stopped.ok === false) {
        const failure: Failure = stopped.failure;
        changes.setState({ notice: { kind: 'failed', failure } });
      }
    },
  };
}
