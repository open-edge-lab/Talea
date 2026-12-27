import type { AnyBranch, BranchRelation, CommitId } from '../generated/api';

/** Ciò su cui si può agire con il tasto destro. */
export type MenuSubject =
  | {
      readonly kind: 'local_branch';
      readonly name: string;
      readonly commit: CommitId;
      readonly isCurrent: boolean;
    }
  | {
      readonly kind: 'remote_branch';
      readonly remote: string;
      readonly name: string;
      readonly commit: CommitId;
    }
  | { readonly kind: 'remote'; readonly name: string }
  | { readonly kind: 'tag'; readonly name: string; readonly commit: CommitId }
  | { readonly kind: 'stash'; readonly commit: CommitId; readonly message: string }
  | { readonly kind: 'work_tree'; readonly folder: string; readonly isCurrent: boolean }
  | { readonly kind: 'commit'; readonly commit: CommitId; readonly subject: string }
  /** Un branch lasciato su un altro. Uno dei due è quello corrente. */
  | {
      readonly kind: 'drop';
      /** Quello che non è corrente. */
      readonly other: AnyBranch;
      readonly title: string;
    };

/** Voce di un menu. */
export interface MenuEntry {
  readonly label: string;
  /** Il nome che git dà alla stessa cosa, per chi lo conosce già. */
  readonly detail?: string;
  /** Vero se fa sparire qualcosa. */
  readonly isDangerous?: boolean;
  readonly run: () => void;
}

/** Voci nell'ordine in cui compaiono; `null` è una riga di separazione. */
export type MenuEntries = readonly (MenuEntry | null)[];

/** Distanza del branch corrente da un altro, o `null` se non la si conosce. */
export type Relation = BranchRelation | null;

/** Branch diverso da quello corrente di cui il menu mostra le azioni, se ce n'è uno. */
export function otherBranchOf(subject: MenuSubject): AnyBranch | null {
  if (subject.kind === 'drop') {
    return subject.other;
  }
  return subject.kind === 'local_branch' && subject.isCurrent === true ? null : branchOf(subject);
}

export function branchOf(subject: MenuSubject): AnyBranch | null {
  switch (subject.kind) {
    case 'local_branch':
      return { kind: 'local', name: subject.name };
    case 'remote_branch':
      return { kind: 'remote', remote: subject.remote, name: subject.name };
    default:
      return null;
  }
}

/** Toglie le separazioni all'inizio, alla fine e ripetute. */
export function tidy(entries: MenuEntries): MenuEntries {
  return entries.filter((entry, index) => {
    const next = entries.slice(index + 1).find((other) => other !== null);
    const isFirst = entries.slice(0, index).every((other) => other === null);
    return (
      entry !== null || (isFirst === false && next !== undefined && entries[index + 1] !== null)
    );
  });
}
