import type { Changing } from '../changes/changing';
import type { AnyBranch, UndoLabel } from '../generated/api';
import type { NameProblem } from '../questions/names';
import type { Failure } from '../transport/transport';
import type { WorkspaceParts } from '../workspace/workspace-state';
import { isRemoteTaken } from './addresses';

const REFERENCES = { references: true, files: false };

/** Quali remoti conosce il repository, e che cosa seguono i suoi branch. */
export interface RemoteSettingsActions {
  /** Chiede nome e indirizzo, poi scarica ciò che c'è. Vero se l'utente lo ha aggiunto. */
  readonly addRemote: () => Promise<boolean>;
  readonly renameRemote: (name: string) => Promise<void>;
  readonly changeRemoteUrl: (name: string) => Promise<void>;
  readonly removeRemote: (name: string) => Promise<void>;
  /** Chiede da quale branch remoto riceve un branch locale. */
  readonly followBranch: (name: string) => Promise<void>;
}

export function createRemoteSettings(
  parts: WorkspaceParts,
  changing: Changing,
  fetch: (remote: string) => Promise<void>,
): RemoteSettingsActions {
  const { repository: opened, state, transport } = parts;
  const repository = opened.id;
  const { ask, call, settle } = changing;

  const check = (name: string): NameProblem | null =>
    isRemoteTaken(name, state.getState().remotes) === true ? 'taken' : null;

  /** Un errore si legge nella domanda, senza perdere ciò che si è scritto. */
  async function explain(
    result: Awaited<ReturnType<typeof call>>,
    change: UndoLabel,
  ): Promise<Failure | null> {
    if (result?.ok === false) {
      return result.failure;
    }
    await settle(result, REFERENCES, change);
    return null;
  }

  return {
    addRemote: async () => {
      // Quelli già noti possono non essere ancora arrivati, e il nome proposto dipende da loro.
      const known = await transport.call('remote.list', { repository });
      if (known.ok === true) {
        state.setState({ remotes: known.value.remotes });
      }
      const { remotes } = state.getState();
      let added: string | null = null;
      const confirm = async (name: string, address: string) => {
        const result = await call('remote.add', { repository, name, address });
        const failure = await explain(result, { kind: 'remote_added', name });
        added = result?.ok === true ? name : null;
        return failure;
      };
      const proposal = remotes.length === 0 ? 'origin' : '';
      await ask({ kind: 'add_remote', proposal, check, confirm });
      if (added === null) {
        return false;
      }
      await fetch(added);
      return true;
    },
    renameRemote: async (name) => {
      const confirm = async (newName: string) => {
        const result = await call('remote.rename', { repository, name, newName });
        return explain(result, { kind: 'remote_renamed', from: name, to: newName });
      };
      await ask({ kind: 'rename_remote', name, check, confirm });
    },
    changeRemoteUrl: async (name) => {
      const remote = state.getState().remotes.find((known) => known.name === name);
      if (remote === undefined) {
        return;
      }
      const confirm = async (address: string) => {
        const result = await call('remote.change_url', { repository, name, address });
        return explain(result, { kind: 'remote_moved', name });
      };
      await ask({ kind: 'remote_address', remote, confirm });
    },
    removeRemote: async (name) => {
      if ((await ask({ kind: 'remove_remote', name })) === true) {
        const result = await call('remote.remove', { repository, name });
        await settle(result, REFERENCES, { kind: 'remote_removed', name });
      }
    },
    followBranch: async (name) => {
      const { references } = state.getState();
      if (references.kind !== 'ready') {
        return;
      }
      const { branches, remoteBranches } = references.value;
      const confirm = async (followed: AnyBranch | null) => {
        const result = await call('branch.follow', { repository, name, followed });
        return explain(result, { kind: 'followed', name });
      };
      const current = branches.find((branch) => branch.name === name)?.upstream ?? null;
      await ask({ kind: 'follow_branch', name, current, known: remoteBranches, confirm });
    },
  };
}
