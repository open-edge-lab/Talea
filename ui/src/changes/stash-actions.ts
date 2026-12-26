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
  const { ask, call, settle } = changing;
  return {
    stash: async () => {
      const result = await call('stash.push', { repository, message: null });
      await settle(result, EVERYTHING, { kind: 'stashed' });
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
      const confirm = async () => {
        const result = await call('stash.drop', { repository, stash });
        await settle(result, REFERENCES, { kind: 'stash_dropped' });
        return null;
      };
      await ask({ kind: 'drop_stash', message, confirm });
    },
  };
}
