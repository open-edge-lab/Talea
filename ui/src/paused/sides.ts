import type { CommitId, Head, References, WorkTreeStatus } from '../generated/api';

/** Nomi con cui l'utente riconosce le due versioni di un file in conflitto. */
export interface Sides {
  readonly ours: string;
  readonly theirs: string;
}

/** Come chiamare ciò che non ha un nome suo. */
export interface SideWords {
  readonly stash: string;
  readonly opposite: string;
  readonly patch: string;
  readonly commit: string;
  /** Le modifiche dell'utente, e quelle ricevute con un pull. */
  readonly mine: string;
  readonly arrived: string;
}

/**
 * In un rebase le parti di git sono scambiate rispetto a ciò che ci si aspetta: "nostro" è il branch su
 * cui si riparte. Con i nomi al loro posto non c'è nulla da ricordare.
 */
export function sidesOf(
  { paused, head }: WorkTreeStatus,
  references: References | null,
  words: SideWords,
): Sides {
  const ours = nameOfHead(head);
  switch (paused?.kind) {
    case undefined:
      return { ours, theirs: words.stash };
    case 'merge':
      return { ours, theirs: paused.from ?? nameOfCommit(paused.commit, references) };
    case 'rebase':
      return { ours: nameOfCommit(paused.onto, references), theirs: paused.branch ?? words.commit };
    case 'cherry_pick':
      return { ours, theirs: paused.commit === null ? words.commit : shortId(paused.commit) };
    case 'revert':
      return { ours, theirs: words.opposite };
    case 'apply_patches':
      return { ours, theirs: words.patch };
    case 'work_return':
      return { ours: words.arrived, theirs: words.mine };
  }
}

export function nameOfHead(head: Head): string {
  return head.kind === 'detached' ? shortId(head.commit) : head.name;
}

/** Nome di un branch che si trova su quel commit, o l'inizio del suo SHA. */
export function nameOfCommit(commit: CommitId, references: References | null): string {
  const isThere = (branch: { readonly commit: CommitId }) => branch.commit === commit;
  const local = references?.branches.find(isThere);
  if (local !== undefined) {
    return local.name;
  }
  const remote = references?.remoteBranches.find(isThere);
  return remote === undefined ? shortId(commit) : `${remote.remote}/${remote.name}`;
}

function shortId(commit: CommitId): string {
  return commit.slice(0, 7);
}
