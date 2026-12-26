import type { CommitId, UndoLabel } from '../generated/api';
import { isTaken, type NameProblem } from '../questions/names';
import type { Failure } from '../transport/transport';
import type { WorkspaceParts } from '../workspace/workspace-state';
import type { Changing } from './changing';
import { move } from './moving';

const REFERENCES = { references: true, files: false };
const EVERYTHING = { references: true, files: true };

/** Azioni su branch e tag. */
export interface BranchActions {
  readonly switchTo: (name: string) => Promise<void>;
  /** Passa al branch locale con lo stesso nome o, se non c'è, lo crea. */
  readonly switchToRemote: (remote: string, name: string) => Promise<void>;
  readonly switchToCommit: (commit: CommitId) => Promise<void>;
  /** Chiede il nome, poi crea il branch sul commit indicato. */
  readonly createBranch: (start: CommitId) => Promise<void>;
  readonly renameBranch: (name: string) => Promise<void>;
  /** Se dei commit si trovano solo lì, prima lo dice. */
  readonly deleteBranch: (name: string) => Promise<void>;
  readonly createTag: (commit: CommitId) => Promise<void>;
  readonly deleteTag: (name: string) => Promise<void>;
}

export function createBranchActions(parts: WorkspaceParts, changing: Changing): BranchActions {
  const { repository: opened, state } = parts;
  const repository = opened.id;
  const { ask, call, settle } = changing;

  const switched = (to: string): UndoLabel => ({ kind: 'switched', to });

  async function switchTo(name: string): Promise<void> {
    const run = (localChanges: 'keep' | 'put_aside') =>
      call('branch.switch', { repository, name, localChanges });
    await move(changing, run, switched(name));
  }

  /** Nomi già usati da un altro branch o da un altro tag. */
  function known(kind: 'branches' | 'tags'): readonly string[] {
    const { references } = state.getState();
    return references.kind === 'ready' ? references.value[kind].map(({ name }) => name) : [];
  }

  /** Dopo un'operazione chiesta da una domanda: un errore si legge lì, senza perdere ciò che si è scritto. */
  async function explain(
    result: Awaited<ReturnType<typeof call>>,
    refresh: typeof REFERENCES,
    change: UndoLabel,
  ): Promise<Failure | null> {
    if (result?.ok === false) {
      return result.failure;
    }
    await settle(result, refresh, change);
    return null;
  }

  return {
    switchTo,
    switchToRemote: async (remote, name) => {
      if (known('branches').includes(name) === true) {
        await switchTo(name);
        return;
      }
      const run = (localChanges: 'keep' | 'put_aside') =>
        call('branch.track', { repository, remote, name, localChanges });
      await move(changing, run, { kind: 'branch_created', name });
    },
    switchToCommit: async (commit) => {
      const run = (localChanges: 'keep' | 'put_aside') =>
        call('head.detach', { repository, commit, localChanges });
      await move(changing, run, switched(commit.slice(0, 7)));
    },
    createBranch: async (start) => {
      const check = (name: string): NameProblem | null =>
        isTaken(name, known('branches')) === true ? 'taken' : null;
      const confirm = async (name: string, isSwitching: boolean) => {
        const change: UndoLabel = { kind: 'branch_created', name };
        if (isSwitching === false) {
          const input = { repository, name, start, switch: null };
          return explain(await call('branch.create', input), REFERENCES, change);
        }
        // La domanda si chiude: può servirne un'altra, se delle modifiche locali sono d'intralcio.
        void move(
          changing,
          (localChanges) =>
            call('branch.create', { repository, name, start, switch: localChanges }),
          change,
        );
        return null;
      };
      await ask({ kind: 'new_branch', start, check, confirm });
    },
    renameBranch: async (name) => {
      const others = known('branches').filter((other) => other !== name);
      const check = (newName: string): NameProblem | null =>
        newName === name || isTaken(newName, others) === true ? 'taken' : null;
      const confirm = async (newName: string) => {
        const result = await call('branch.rename', { repository, name, newName });
        return explain(result, REFERENCES, { kind: 'branch_renamed', from: name, to: newName });
      };
      await ask({ kind: 'rename_branch', name, check, confirm });
    },
    deleteBranch: async (name) => {
      const change: UndoLabel = { kind: 'branch_deleted', name };
      const result = await call('branch.delete', { repository, name });
      if (result?.ok !== true || result.value.kind === 'deleted') {
        await settle(result, REFERENCES, change);
        return;
      }
      const confirm = async () => {
        const forced = await call('branch.delete_unmerged', { repository, name });
        await settle(forced, REFERENCES, change);
        return null;
      };
      await ask({ kind: 'delete_unmerged', name, commits: result.value.commits, confirm });
    },
    createTag: async (commit) => {
      const check = (name: string): NameProblem | null =>
        isTaken(name, known('tags')) === true ? 'taken' : null;
      const confirm = async (name: string, message: string) => {
        const text = message.trim() === '' ? null : message.trim();
        const result = await call('tag.create', { repository, name, commit, message: text });
        return explain(result, REFERENCES, { kind: 'tag_created', name });
      };
      await ask({ kind: 'new_tag', commit, check, confirm });
    },
    deleteTag: async (name) => {
      const result = await call('tag.delete', { repository, name });
      await settle(result, EVERYTHING, { kind: 'tag_deleted', name });
    },
  };
}
