import type {
  ChangeKind,
  CommitId,
  ConflictKind,
  FileChange,
  WorkTreeStatus,
} from '../generated/api';

/** Da dove viene la versione di un file da confrontare. */
export type FileSource =
  { readonly kind: 'commit'; readonly commit: CommitId } | { readonly kind: ChangeGroup };

/** Gruppi in cui si dividono le modifiche locali, nell'ordine in cui compaiono. */
export const CHANGE_GROUPS = ['conflicted', 'staged', 'unstaged', 'untracked'] as const;
export type ChangeGroup = (typeof CHANGE_GROUPS)[number];

/** Che cosa è successo a un file. */
export type FileMark = ChangeKind['kind'] | ConflictKind | 'untracked';

/** File di un elenco, di cui si possono aprire le differenze. */
export interface ListedFile {
  readonly source: FileSource;
  readonly path: string;
  /** Nome di prima, se è stato rinominato o copiato. */
  readonly previousPath: string | null;
  readonly mark: FileMark;
}

export function filesOfCommit(
  commit: CommitId,
  changes: readonly FileChange[],
): readonly ListedFile[] {
  const source: FileSource = { kind: 'commit', commit };
  return changes.map((change) => fromChange(source, change));
}

export function filesOfGroup(status: WorkTreeStatus, group: ChangeGroup): readonly ListedFile[] {
  const source: FileSource = { kind: group };
  switch (group) {
    case 'staged':
    case 'unstaged':
      return status[group].map((change) => fromChange(source, change));
    case 'untracked':
      return status.untracked.map((path) => ({
        source,
        path,
        previousPath: null,
        mark: 'untracked',
      }));
    case 'conflicted':
      return status.conflicted.map(({ path, conflict }) => ({
        source,
        path,
        previousPath: null,
        mark: conflict,
      }));
  }
}

function fromChange(source: FileSource, { path, change }: FileChange): ListedFile {
  const previousPath = change.kind === 'renamed' || change.kind === 'copied' ? change.from : null;
  return { source, path, previousPath, mark: change.kind };
}

export function countChanges(status: WorkTreeStatus): number {
  return CHANGE_GROUPS.reduce((count, group) => count + status[group].length, 0);
}

/** Vero se i due indicano la stessa versione dello stesso file. */
export function isSameFile(one: ListedFile | null, other: ListedFile | null): boolean {
  if (one === null || other === null) {
    return one === other;
  }
  return one.path === other.path && isSameSource(one.source, other.source);
}

function isSameSource(one: FileSource, other: FileSource): boolean {
  return one.kind === 'commit' && other.kind === 'commit'
    ? one.commit === other.commit
    : one.kind === other.kind;
}
