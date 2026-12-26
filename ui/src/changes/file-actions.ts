import { isRepository, type ListedFile, namesOf } from '../workspace/files';
import type { WorkspaceParts } from '../workspace/workspace-state';
import type { Changing } from './changing';

const FILES = { references: false, files: true };

/** Azioni su file interi. */
export interface FileActions {
  readonly stage: (files: readonly ListedFile[]) => Promise<void>;
  readonly unstage: (files: readonly ListedFile[]) => Promise<void>;
  /** Chiede conferma, poi scarta ciò che non è in stage. */
  readonly discard: (files: readonly ListedFile[]) => Promise<void>;
  /** Chiede conferma, poi riporta tutto all'ultimo commit. `count` è quanti file lo sentiranno. */
  readonly discardAll: (count: number) => Promise<void>;
}

export function createFileActions(parts: WorkspaceParts, changing: Changing): FileActions {
  const repository = parts.repository.id;
  const { ask, call, settle } = changing;
  return {
    stage: async (files) => {
      const names = namesOfAll(files);
      if (names.length > 0) {
        await settle(await call('stage.files', { repository, files: names }), FILES);
      }
    },
    unstage: async (files) => {
      const input = { repository, files: files.flatMap(namesOf) };
      await settle(await call('unstage.files', input), FILES);
    },
    discard: async (files) => {
      const confirm = async () => {
        const input = { repository, files: files.map(({ path }) => path) };
        const result = await call('discard.files', input);
        await settle(result, FILES, { kind: 'discard', files: files.length });
        return null;
      };
      await ask({ kind: 'discard', files, confirm });
    },
    discardAll: async (count) => {
      const confirm = async () => {
        const result = await call('discard.all', { repository });
        await settle(result, FILES, { kind: 'discard', files: count });
        return null;
      };
      await ask({ kind: 'discard_all', files: count, confirm });
    },
  };
}

/** Un repository dentro questo entra in stage solo se lo si sceglie, mai insieme agli altri. */
export function namesOfAll(files: readonly ListedFile[]): readonly string[] {
  const wanted = files.length === 1 ? files : files.filter((file) => isRepository(file) === false);
  return wanted.flatMap(namesOf);
}
