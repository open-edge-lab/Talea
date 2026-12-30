import { type Changing, type ChangingParts, isError } from '../changes/changing';
import { finish, move, showConflicts } from '../changes/moving';
import type { FetchOutcome, PullOutcome } from '../generated/api';
import type { Failure, Result } from '../transport/transport';
import { createNetwork, type NetworkButton, type OverNetwork } from './network';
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
  const connect = createNetwork(parts, changing);
  /** Vero se dopo un pull mancano ancora gli altri branch: li ha fermati ciò che l'utente ha chiesto intanto. */
  let areOthersWaiting = false;

  const overNetwork: OverNetwork = async (button, work, options) => {
    try {
      return await connect(button, work, options);
    } finally {
      if (areOthersWaiting === true) {
        void fetchOthers();
      }
    }
  };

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
      changes.setState({ notice: { kind: 'fetched', notWritten: countNotWritten() } });
    } else {
      explain(result?.failure ?? null, () => fetch(remote));
    }
  }

  function countNotWritten(): number {
    const { leftOut } = parts.state.getState();
    return leftOut.filter(({ isTag, why }) => isTag === false && why.kind === 'not_written').length;
  }

  /** Non disturba: se non riesce, o se il posto è occupato, ci si riproverà. */
  async function fetchQuietly(): Promise<Result<FetchOutcome>> {
    const input = { repository: repository.id, remote: null, isAutomatic: true };
    const result = await transport.call('remote.fetch', input);
    if (result.ok === true && result.value === 'done') {
      // Può essere arrivato solo un branch che qui non si può scaricare: sul disco non cambia nulla.
      await parts.refresh(REFERENCES);
    }
    return result;
  }

  /**
   * Per non far aspettare un pull porta solo il branch che si segue: gli altri e i tag arrivano subito dopo. Falso se
   * li deve chiedere l'utente, per esempio perché il server vuole ogni volta una password.
   */
  async function fetchOthers(): Promise<boolean> {
    areOthersWaiting = false;
    const result = await fetchQuietly();
    if (result.ok === true) {
      return result.value === 'done';
    }
    areOthersWaiting = isError(result.failure, 'change_interrupted');
    return areOthersWaiting;
  }

  function tellOthersAreMissing(): void {
    const { notice } = changes.getState();
    if (notice === null) {
      changes.setState({ notice: { kind: 'others_missing' } });
    } else if (notice.kind === 'pulled' || notice.kind === 'up_to_date') {
      changes.setState({ notice: { ...notice, areOthersMissing: true } });
    }
  }

  /** `withdrawn` è l'ultimo dei commit che l'utente ha visto non esserci più nel remoto, e che non vuole tenere. */
  function ask(how: Pull, withdrawn: string | null) {
    return how === 'pull.rebase'
      ? call(how, { repository: repository.id, withdrawn })
      : call(how, { repository: repository.id });
  }

  /** Vero se ora il branch contiene tutto ciò che c'è nel remoto. */
  async function receive(
    how: Pull = 'pull.start',
    withdrawn: string | null = null,
  ): Promise<boolean> {
    if (changes.getState().network !== null) {
      return false;
    }
    const result = await overNetwork('receive', () => ask(how, withdrawn));
    if (result?.ok === true) {
      const others = fetchOthers();
      await tell(result.value);
      void others.then((haveArrived) => haveArrived === false && tellOthersAreMissing());
      return result.value.kind === 'done' || result.value.kind === 'up_to_date';
    }
    // Ciò che è stato scaricato resta, anche se poi non si è potuto unire.
    await settle(null, EVERYTHING);
    explain(result?.failure ?? null, async () => {
      await receive(how, withdrawn);
    });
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
    const { from: branch, withdrawn, last, own } = outcome;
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
      await receive('pull.rebase', last);
    }
  }

  const settings = createRemoteSettings(parts, changing, fetch);
  const pushing = createPushActions(parts, changing, {
    overNetwork,
    explain: (failure, retry) => explain(failure, retry, 'send'),
    pull: () => receive(),
    addRemote: settings.addRemote,
  });

  return {
    ...settings,
    ...pushing,
    fetch,
    pull,
    explainAutomaticFetch: (isOn) =>
      changes.setState({ notice: { kind: 'automatic_fetch', isOn } }),
    fetchQuietly: async () => {
      await fetchQuietly();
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
