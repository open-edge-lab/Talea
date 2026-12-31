import type {
  ChangeKind,
  CommitId,
  ConflictKind,
  FileChange,
  WorkTreeStatus,
} from '../generated/api';

/** Un commit, e con che cosa confrontarlo. */
export interface ComparedCommit {
  readonly commit: CommitId;
  /** `null` se è il commit che lo precede. */
  readonly since: CommitId | null;
}

/** Da dove viene la versione di un file da confrontare. */
export type FileSource =
  ({ readonly kind: 'commit' } & ComparedCommit) | { readonly kind: ChangeGroup };

/** Gruppi in cui git divide le modifiche locali. */
const CHANGE_GROUPS = ['conflicted', 'unstaged', 'untracked', 'staged'] as const;
export type ChangeGroup = (typeof CHANGE_GROUPS)[number];

/** Elenchi in cui si mostrano: i file nuovi stanno insieme agli altri che non sono in stage. */
export type ChangeList = Exclude<ChangeGroup, 'untracked'>;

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
  { commit, since }: ComparedCommit,
  changes: readonly FileChange[],
): readonly ListedFile[] {
  const source: FileSource = { kind: 'commit', commit, since };
  return changes.map((change) => fromChange(source, change));
}

/** Modifiche locali, nell'ordine in cui compaiono. */
export function changedFiles(status: WorkTreeStatus): readonly ListedFile[] {
  return [
    ...filesOfList(status, 'conflicted'),
    ...filesOfList(status, 'unstaged'),
    ...filesOfList(status, 'staged'),
  ];
}

export function filesOfList(status: WorkTreeStatus, list: ChangeList): readonly ListedFile[] {
  const files = filesOfGroup(status, list);
  if (list !== 'unstaged') {
    return files;
  }
  const all = [...files, ...filesOfGroup(status, 'untracked')];
  return all.sort((one, other) => (one.path < other.path ? -1 : 1));
}

function filesOfGroup(status: WorkTreeStatus, group: ChangeGroup): readonly ListedFile[] {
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

/** Nomi da indicare a git per occuparsi di un file: di uno rinominato servono entrambi. */
export function namesOf({ path, previousPath, mark }: ListedFile): readonly string[] {
  return previousPath !== null && mark === 'renamed' ? [previousPath, path] : [path];
}

/** Vero per una cartella che è a sua volta un repository: git non ne guarda il contenuto. */
export function isRepository({ path }: ListedFile): boolean {
  return path.endsWith('/');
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
    ? one.commit === other.commit && one.since === other.since
    : one.kind === other.kind;
}

/** Vero se quel file è in conflitto, o lo era e si può ancora cambiare idea. */
export function isConflict({ conflicted, resolved }: WorkTreeStatus, path: string): boolean {
  return [...conflicted, ...resolved].some((file) => file.path === path);
}
