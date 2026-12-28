import type { Changing } from '../changes/changing';
import type {
  PushOutcome,
  RemoteDeletion,
  RemoteDifference,
  RemotePlace,
  UndecidedPlace,
} from '../generated/api';
import type { Failure, Result } from '../transport/transport';
import type { WorkspaceParts } from '../workspace/workspace-state';
import type { OverNetwork } from './network';

const REFERENCES = { references: true, files: false };

/** Inviare a un remoto. Non si può annullare: ciò che arriva lì può essere già sul computer di altri. */
export interface PushActions {
  /** Invia i commit nuovi del branch corrente, con i loro tag se lo si chiede. */
  readonly push: (withTags?: boolean) => Promise<void>;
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

  /** Risultato di un lavoro in rete, se è riuscito. Se non lo è lo racconta. */
  async function send<T>(
    work: () => Promise<Result<T> | null>,
    retry: () => Promise<void>,
  ): Promise<T | null> {
    if (changes.getState().network !== null) {
      return null;
    }
    const result = await overNetwork('send', work);
    // Anche se la connessione è caduta: il remoto può aver ricevuto tutto.
    await settle(null, REFERENCES);
    if (result?.ok === true) {
      return result.value;
    }
    explain(result?.failure ?? null, retry);
    return null;
  }

  /** Invia un branch, e se non si può chiede che cosa fare. `onBehind` decide che cosa, se nel remoto c'è altro. */
  async function sendBranch(
    work: () => Promise<Result<PushOutcome> | null>,
    onBehind: (difference: RemoteDifference) => Promise<void> = askWhatToDo,
  ): Promise<void> {
    const outcome = await send(work, () => sendBranch(work, onBehind));
    if (outcome === null) {
      return;
    }
    switch (outcome.kind) {
      case 'done':
        changes.setState({ notice: { kind: 'pushed', outcome } });
        return;
      case 'up_to_date':
        changes.setState({ notice: { kind: 'nothing_to_push' } });
        return;
      case 'rejected':
      case 'refused':
        refuse(outcome);
        return;
      case 'undecided':
        await publish(outcome.choice);
        return;
      case 'behind':
        await onBehind(outcome.difference);
        return;
    }
  }

  function refuse({ kind, output }: { kind: 'rejected' | 'refused'; output: string }): void {
    const by = kind === 'rejected' ? 'server' : 'hook';
    changes.setState({ notice: { kind: 'push_refused', by, output } });
  }

  const push = (withTags = false) =>
    sendBranch(() => call('push.branch', { repository, withTags }));

  /** Chiede dove inviare un branch che non ha ancora un posto nel remoto. */
  async function publish(choice: UndecidedPlace): Promise<void> {
    if (choice.remotes.length === 0) {
      if ((await addRemote()) === true) {
        await push();
      }
      return;
    }
    const { references } = parts.state.getState();
    const known = references.kind === 'ready' ? references.value.remoteBranches : [];
    let chosen: RemotePlace | null = null;
    const confirm = async (to: RemotePlace) => {
      chosen = to;
      return null;
    };
    await ask({ kind: 'publish', choice, known, confirm });
    if (chosen !== null) {
      const place: RemotePlace = chosen;
      await sendBranch(() => call('push.publish', { repository, ...place }));
    }
  }

  /** Nel remoto c'è qualcosa che si perderebbe: di solito va unito, a meno che non siano versioni superate. */
  async function askWhatToDo(difference: RemoteDifference): Promise<void> {
    if (difference.isOwnRewrite === true) {
      await askOverwrite(difference);
      return;
    }
    if ((await ask({ kind: 'pull_first', missing: difference.missing })) === true) {
      await pullAndPush();
    }
  }

  async function pullAndPush(): Promise<void> {
    if ((await pull()) === true) {
      await push();
    }
  }

  async function askOverwrite(difference: RemoteDifference): Promise<void> {
    const merge = () => void pullAndPush();
    if ((await ask({ kind: 'overwrite_remote', difference, merge })) === true) {
      const { branch, to, commit } = difference;
      const input = { repository, branch, ...to, seen: commit };
      // Se intanto è arrivato altro l'utente non l'ha visto: glielo si chiede di nuovo.
      await sendBranch(() => call('push.overwrite', input), askOverwrite);
    }
  }

  function tellDeletion(name: string, outcome: RemoteDeletion): void {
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
    const outcome = await send(work, () => sendDeletion(name, work));
    if (outcome !== null) {
      tellDeletion(name, outcome);
    }
  }

  async function pushTag(name: string): Promise<void> {
    const work = () => call('push.tag', { repository, remote: null, name });
    const outcome = await send(work, () => pushTag(name));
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
