import type { WorktreeBranch } from '../generated/api';
import type { WorkspaceParts } from '../workspace/workspace-state';
import type { Changing } from './changing';

const REFERENCES = { references: true, files: false };

/** Azioni sulle altre cartelle di lavoro dello stesso repository. */
export interface WorkTreeActions {
  /** Chiede dove, poi apre un branch in una cartella nuova. `onDone` riceve il suo percorso. */
  readonly addWorkTree: (branch: WorktreeBranch, onDone: (folder: string) => void) => Promise<void>;
  /** Chiede conferma, poi elimina la cartella se non contiene modifiche. */
  readonly removeWorkTree: (folder: string) => Promise<void>;
}

export function createWorkTreeActions(parts: WorkspaceParts, changing: Changing): WorkTreeActions {
  const { id: repository, layout } = parts.repository;
  const { ask, call, settle } = changing;
  const root = layout.kind === 'bare' ? layout.gitDir : layout.workTree;
  return {
    addWorkTree: async (branch, onDone) => {
      const confirm = async (folder: string) => {
        const result = await call('worktree.add', { repository, folder, branch });
        if (result?.ok === false) {
          return result.failure;
        }
        await settle(result, REFERENCES, { kind: 'work_tree_added', folder });
        if (result !== null) {
          onDone(folder);
        }
        return null;
      };
      const proposal = folderBeside(root, branch.name);
      await ask({ kind: 'new_folder', branch: branch.name, proposal, confirm });
    },
    removeWorkTree: async (folder) => {
      const confirm = async () => {
        const result = await call('worktree.remove', { repository, folder });
        await settle(result, REFERENCES, { kind: 'work_tree_removed', folder });
        return null;
      };
      await ask({ kind: 'remove_folder', folder, confirm });
    },
  };
}

/** Per esempio `D:\Projects\talea-feature-one`, accanto a `D:\Projects\talea`. */
export function folderBeside(root: string, branch: string): string {
  return `${root.replace(/[\\/]+$/, '')}-${branch.replaceAll('/', '-')}`;
}
