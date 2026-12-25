import type { CommitId, References } from '../generated/api';

/** Nome che indica un commit, da mostrare accanto al suo nodo. */
export interface GraphLabel {
  readonly kind: 'local' | 'remote' | 'tag';
  readonly name: string;
  /** Branch su cui si lavora. */
  readonly isCurrent: boolean;
  /** Lo stesso branch sul server è allo stesso punto: basta un'etichetta sola. */
  readonly isAlsoRemote: boolean;
}

/**
 * Etichette di ogni commit: prima il branch corrente, poi gli altri locali, i remoti e i tag.
 *
 * `isVisible` riceve il nome completo del branch, per esempio `refs/heads/main`.
 */
export function labelsByCommit(
  references: References,
  isVisible: (reference: string) => boolean,
): ReadonlyMap<CommitId, readonly GraphLabel[]> {
  const { head } = references;
  const current = head.kind === 'branch' ? head.name : null;
  const labels = new Map<CommitId, GraphLabel[]>();
  const add = (commit: CommitId, label: GraphLabel) => {
    const list = labels.get(commit) ?? [];
    labels.set(commit, label.isCurrent === true ? [label, ...list] : [...list, label]);
  };
  const paired = new Set<string>();
  const remotes = references.remoteBranches.filter(({ remote, name }) =>
    isVisible(remoteReference(remote, name)),
  );
  for (const { name, commit } of references.branches) {
    if (isVisible(localReference(name)) === true) {
      const twin = remotes.find((branch) => branch.name === name && branch.commit === commit);
      if (twin !== undefined) {
        paired.add(remoteReference(twin.remote, twin.name));
      }
      const isAlsoRemote = twin !== undefined;
      add(commit, { kind: 'local', name, isCurrent: name === current, isAlsoRemote });
    }
  }
  for (const { remote, name, commit } of remotes) {
    if (paired.has(remoteReference(remote, name)) === false) {
      add(commit, { kind: 'remote', name, isCurrent: false, isAlsoRemote: false });
    }
  }
  for (const { name, commit } of references.tags) {
    add(commit, { kind: 'tag', name, isCurrent: false, isAlsoRemote: false });
  }
  return labels;
}

export function localReference(name: string): string {
  return `refs/heads/${name}`;
}

export function remoteReference(remote: string, name: string): string {
  return `refs/remotes/${remote}/${name}`;
}
