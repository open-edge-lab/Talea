import type { CommitId } from '../generated/api';
import type { WorkspaceParts } from '../workspace/workspace-state';
import type { Changing } from './changing';
import { finish } from './moving';

const EVERYTHING = { references: true, files: true };
const REFERENCES = { references: true, files: false };

/** Azioni sulle modifiche messe da parte. */
export interface StashActions {
  /** Mette da parte tutte le modifiche locali, anche ai file nuovi. */
  readonly stash: () => Promise<void>;
  /** Rimette le modifiche al loro posto e le toglie dall'elenco. */
  readonly popStash: (stash: CommitId) => Promise<void>;
  /** Rimette le modifiche al loro posto e le tiene anche da parte. */
  readonly applyStash: (stash: CommitId) => Promise<void>;
  /** Chiede conferma, poi le elimina. */
  readonly dropStash: (stash: CommitId, message: string) => Promise<void>;
}

export function createStashActions(parts: WorkspaceParts, changing: Changing): StashActions {
  const repository = parts.repository.id;
  const { ask, call, changes, settle } = changing;
  return {
    stash: async () => {
      const result = await call('stash.push', { repository, message: null });
      const change = { kind: 'stashed' } as const;
      await settle(result, EVERYTHING, change);
      if (result?.ok === true && result.value.keptInTrash.length > 0) {
        const { keptInTrash } = result.value;
        const remains = { isWorkStashed: false, strayCommits: 0, keptInTrash };
        changes.setState({ notice: { kind: 'done_with_remains', change, ...remains } });
      }
    },
    popStash: async (stash) => {
      const result = await call('stash.pop', { repository, stash });
      await finish(changing, result, { kind: 'stash_popped' });
    },
    applyStash: async (stash) => {
      const result = await call('stash.apply', { repository, stash });
      await finish(changing, result, { kind: 'stash_applied' });
    },
    dropStash: async (stash, message) => {
      if ((await ask({ kind: 'drop_stash', message })) === true) {
        const result = await call('stash.drop', { repository, stash });
        await settle(result, REFERENCES, { kind: 'stash_dropped' });
      }
    },
  };
}
