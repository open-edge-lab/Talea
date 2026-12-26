import type { ChosenLines } from '../generated/api';
import type { ListedFile } from '../workspace/files';
import type { WorkspaceParts } from '../workspace/workspace-state';
import type { Changing } from './changing';

const FILES = { references: false, files: true };

/** Righe scelte in una differenza. */
export interface LineChoice {
  readonly file: ListedFile;
  readonly lines: ChosenLines;
  /** Differenza che l'utente ha davanti: se nel frattempo è cambiata non si modifica nulla. */
  readonly version: string;
}

/** Azioni su singole righe di un file. */
export interface LineActions {
  readonly stageLines: (choice: LineChoice) => Promise<void>;
  readonly unstageLines: (choice: LineChoice) => Promise<void>;
  /** Chiede conferma, poi le scarta. */
  readonly discardLines: (choice: LineChoice) => Promise<void>;
}

export function createLineActions(parts: WorkspaceParts, changing: Changing): LineActions {
  const repository = parts.repository.id;
  const { ask, call, settle } = changing;
  return {
    stageLines: async ({ file, lines, version }) => {
      const input = { repository, path: file.path, lines, version };
      await settle(await call('stage.lines', input), FILES);
    },
    unstageLines: async ({ file, lines, version }) => {
      const { path, previousPath } = file;
      const input = { repository, path, previousPath, lines, version };
      await settle(await call('unstage.lines', input), FILES);
    },
    discardLines: async ({ file, lines, version }) => {
      const count = lines.added.length + lines.removed.length;
      const confirm = async () => {
        const input = { repository, path: file.path, lines, version };
        const result = await call('discard.lines', input);
        await settle(result, FILES, { kind: 'discard_lines', lines: count });
        return null;
      };
      await ask({ kind: 'discard_lines', lines: count, confirm });
    },
  };
}
