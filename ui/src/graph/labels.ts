import type { CommitId, References } from '../generated/api';

/** Nome che indica un commit, da mostrare accanto al suo nodo. */
export interface GraphLabel {
  readonly kind: 'local' | 'remote' | 'tag';
  readonly name: string;
  /** Manca per i branch locali e i tag. */
  readonly remote: string | null;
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
  const remotes = references.remoteBranches.filter(({ remote, name }) =>
    isVisible(remoteReference(remote, name)),
  );
  const locals = references.branches.filter(({ name }) => isVisible(localReference(name)));
  const place = ({ name, commit }: { readonly name: string; readonly commit: CommitId }) =>
    `${commit} ${name}`;
  const remotePlaces = new Set(remotes.map(place));
  const localPlaces = new Set(locals.map(place));
  for (const branch of locals) {
    const { name, commit } = branch;
    const isAlsoRemote = remotePlaces.has(place(branch));
    add(commit, { kind: 'local', name, remote: null, isCurrent: name === current, isAlsoRemote });
  }
  // Un branch remoto allo stesso punto di quello locale è già nella sua etichetta.
  for (const branch of remotes.filter((remote) => localPlaces.has(place(remote)) === false)) {
    const { remote, name, commit } = branch;
    add(commit, { kind: 'remote', name, remote, isCurrent: false, isAlsoRemote: false });
  }
  for (const { name, commit } of references.tags) {
    add(commit, { kind: 'tag', name, remote: null, isCurrent: false, isAlsoRemote: false });
  }
  return labels;
}

export function localReference(name: string): string {
  return `refs/heads/${name}`;
}

export function remoteReference(remote: string, name: string): string {
  return `refs/remotes/${remote}/${name}`;
}
