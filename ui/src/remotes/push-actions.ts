import type { Changing } from '../changes/changing';
import type {
  PushOutcome,
  Remote,
  RemoteDeletion,
  RemoteDifference,
  RemotePlace,
  TagPushOutcome,
  UndecidedPlace,
} from '../generated/api';
import type { Failure, Result } from '../transport/transport';
import type { WorkspaceParts } from '../workspace/workspace-state';
import type { OverNetwork } from './network';

const REFERENCES = { references: true, files: false };

/** Non è stato inviato nulla: prima l'utente deve vedere dove. */
type Unconfirmed = Extract<PushOutcome, { kind: 'unconfirmed' }>;

/** Inviare a un remoto. Non si può annullare: ciò che arriva lì può essere già sul computer di altri. */
export interface PushActions {
  /** Invia i commit nuovi del branch corrente, con i loro tag se lo si chiede. */
  readonly push: (withTags?: boolean) => Promise<void>;
  /** Lo stesso, per chi poi ha bisogno di sapere dove. `null` se non è arrivato, o non tutto. */
  readonly sendCurrent: () => Promise<RemotePlace | null>;
  /** Mette il branch corrente al posto di quello del remoto, dopo aver mostrato che cosa si perde. */
  readonly overwriteRemote: () => Promise<void>;
  readonly pushTag: (name: string) => Promise<void>;
  readonly deleteRemoteBranch: (remote: string, name: string) => Promise<void>;
  readonly deleteRemoteTag: (name: string) => Promise<void>;
}

/** Ciò che un invio può chiedere di fare prima. */
export interface BeforePushing {
  readonly overNetwork: OverNetwork;
  /** Racconta un fallimento della rete, e propone di riprovare. */
  readonly explain: (failure: Failure | null, retry: () => Promise<void>) => void;
  /** Vero se il branch ora contiene tutto ciò che c'è nel remoto. */
  readonly pull: () => Promise<boolean>;
  /** Vero se l'utente ne ha aggiunto uno. */
  readonly addRemote: () => Promise<boolean>;
}

export function createPushActions(
  parts: WorkspaceParts,
  changing: Changing,
  { overNetwork, explain, pull, addRemote }: BeforePushing,
): PushActions {
  const repository = parts.repository.id;
  const { changes, ask, call, settle } = changing;

  /**
   * Risultato di un lavoro in rete, se è riuscito. Se non lo è lo racconta, e se finirebbe dove l'utente non si
   * aspetta glielo chiede.
   */
  async function send<T extends { readonly kind: string }>(
    work: () => Promise<Result<T | Unconfirmed> | null>,
    retry: () => Promise<void>,
  ): Promise<T | null> {
    if (changes.getState().network !== null) {
      return null;
    }
    const result = await overNetwork('send', work);
    // Anche se la connessione è caduta: il remoto può aver ricevuto tutto.
    await settle(null, REFERENCES);
    if (result?.ok !== true) {
      explain(result?.failure ?? null, retry);
      return null;
    }
    const outcome = result.value;
    if (isUnconfirmed(outcome) === false) {
      return outcome;
    }
    return (await askDestination(outcome.remote)) === true ? send(work, retry) : null;
  }

  function askDestination(remote: Remote): Promise<boolean> {
    const { name, sendsTo } = remote;
    const confirm = async () => {
      const confirmed = await call('remote.confirm', { repository, name, sendsTo });
      return confirmed?.ok === false ? confirmed.failure : null;
    };
    return ask({ kind: 'destination', remote, confirm });
  }

  /** Invia un branch, e se non si può chiede che cosa fare. `onBehind` decide che cosa, se nel remoto c'è altro. */
  async function sendBranch(
    work: () => Promise<Result<PushOutcome> | null>,
    onBehind: (difference: RemoteDifference) => Promise<RemotePlace | null> = askWhatToDo,
  ): Promise<RemotePlace | null> {
    const retry = async () => {
      await sendBranch(work, onBehind);
    };
    const outcome = await send<Exclude<PushOutcome, Unconfirmed>>(work, retry);
    if (outcome === null) {
      return null;
    }
    switch (outcome.kind) {
      case 'done':
        changes.setState({ notice: { kind: 'pushed', outcome } });
        return outcome.to;
      case 'up_to_date':
        changes.setState({ notice: { kind: 'nothing_to_push' } });
        return outcome.to;
      case 'rejected':
      case 'refused':
        refuse(outcome);
        return null;
      case 'undecided':
        return publish(outcome.choice);
      case 'behind':
        return onBehind(outcome.difference);
    }
  }

  function refuse({ kind, output }: { kind: 'rejected' | 'refused'; output: string }): void {
    const by = kind === 'rejected' ? 'server' : 'hook';
    changes.setState({ notice: { kind: 'push_refused', by, output } });
  }

  const sendCurrent = (withTags = false) =>
    sendBranch(() => call('push.branch', { repository, withTags }));

  async function push(withTags?: boolean): Promise<void> {
    await sendCurrent(withTags);
  }

  /** Chiede dove inviare un branch che non ha ancora un posto nel remoto. */
  async function publish(choice: UndecidedPlace): Promise<RemotePlace | null> {
    if (choice.remotes.length === 0) {
      return (await addRemote()) === true ? sendCurrent() : null;
    }
    const { references } = parts.state.getState();
    const known = references.kind === 'ready' ? references.value.remoteBranches : [];
    let chosen: RemotePlace | null = null;
    const confirm = async (to: RemotePlace) => {
      chosen = to;
      return null;
    };
    await ask({ kind: 'publish', choice, known, confirm });
    if (chosen === null) {
      return null;
    }
    const place: RemotePlace = chosen;
    return sendBranch(() => call('push.publish', { repository, ...place }));
  }

  /** Nel remoto c'è qualcosa che si perderebbe: di solito va unito, a meno che non siano versioni superate. */
  async function askWhatToDo(difference: RemoteDifference): Promise<RemotePlace | null> {
    if (difference.isOwnRewrite === true) {
      return askOverwrite(difference);
    }
    const isPulling = await ask({ kind: 'pull_first', missing: difference.missing });
    return isPulling === true ? pullAndPush() : null;
  }

  async function pullAndPush(): Promise<RemotePlace | null> {
    return (await pull()) === true ? sendCurrent() : null;
  }

  async function askOverwrite(difference: RemoteDifference): Promise<RemotePlace | null> {
    const merge = () => void pullAndPush();
    if ((await ask({ kind: 'overwrite_remote', difference, merge })) === false) {
      return null;
    }
    const { branch, to, commit } = difference;
    const input = { repository, branch, ...to, seen: commit };
    // Se intanto è arrivato altro l'utente non l'ha visto: glielo si chiede di nuovo.
    return sendBranch(() => call('push.overwrite', input), askOverwrite);
  }

  function tellDeletion(name: string, outcome: Exclude<RemoteDeletion, Unconfirmed>): void {
    switch (outcome.kind) {
      case 'rejected':
      case 'refused':
        refuse(outcome);
        return;
      default:
        changes.setState({
          notice: { kind: 'deleted_from_remote', name, outcome: outcome.kind },
        });
    }
  }

  async function sendDeletion(
    name: string,
    work: () => Promise<Result<RemoteDeletion> | null>,
  ): Promise<void> {
    const retry = () => sendDeletion(name, work);
    const outcome = await send<Exclude<RemoteDeletion, Unconfirmed>>(work, retry);
    if (outcome !== null) {
      tellDeletion(name, outcome);
    }
  }

  async function pushTag(name: string): Promise<void> {
    const work = () => call('push.tag', { repository, remote: null, name });
    const outcome = await send<Exclude<TagPushOutcome, Unconfirmed>>(work, () => pushTag(name));
    if (outcome === null) {
      return;
    }
    switch (outcome.kind) {
      case 'rejected':
      case 'refused':
        refuse(outcome);
        return;
      default:
        changes.setState({
          notice: { kind: 'tag_pushed', name, remote: outcome.remote, outcome: outcome.kind },
        });
    }
  }

  return {
    push,
    sendCurrent,
    pushTag,
    overwriteRemote: async () => {
      const found = await call('push.read_overwritten', { repository });
      if (found?.ok !== true) {
        await settle(found, REFERENCES);
        return;
      }
      switch (found.value.kind) {
        case 'ready':
          await askOverwrite(found.value.difference);
          return;
        case 'undecided':
          await publish(found.value.choice);
          return;
        case 'nothing_there':
          await push();
          return;
      }
    },
    deleteRemoteBranch: async (remote, name) => {
      const found = await call('push.read_deleted', { repository, remote, name });
      if (found?.ok !== true) {
        await settle(found, REFERENCES);
        return;
      }
      const { commit: seen, onlyThere } = found.value;
      if ((await ask({ kind: 'delete_remote_branch', remote, name, onlyThere })) === true) {
        const input = { repository, remote, name, seen };
        await sendDeletion(name, () => call('push.delete_branch', input));
      }
    },
    deleteRemoteTag: async (name) => {
      if ((await ask({ kind: 'delete_remote_tag', name })) === true) {
        const input = { repository, remote: null, name };
        await sendDeletion(name, () => call('push.delete_tag', input));
      }
    },
  };
}

function isUnconfirmed(outcome: { readonly kind: string }): outcome is Unconfirmed {
  return outcome.kind === 'unconfirmed';
}
