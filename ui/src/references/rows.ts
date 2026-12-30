import type {
  BranchDistance,
  CommitId,
  KnownRemotes,
  LeftOutName,
  References,
} from '../generated/api';
import { localReference, remoteReference } from '../graph/labels';
import type { MenuSubject } from '../menus/menu-subject';
import { buildTree, pathOf, type TreeNode } from './tree';

export type SectionKind = 'branches' | 'remotes' | 'workTrees' | 'stashes' | 'tags';

/** Voce del pannello che porta a un commit. */
export interface ReferenceItem {
  readonly section: SectionKind;
  readonly name: string;
  readonly commit: CommitId | null;
  /** Nome completo di un branch, con cui lo si nasconde o isola nel grafo. */
  readonly branch: string | null;
  readonly isCurrent: boolean;
  readonly distance: BranchDistance | null;
  /** Branch su cui si trova un worktree. */
  readonly workTreeBranch: string | null;
  /** Ciò su cui agisce il suo menu. */
  readonly subject: MenuSubject;
}

/** Riga del pannello: tutte hanno la stessa altezza. */
export type PanelRow =
  | {
      readonly kind: 'section';
      readonly key: SectionKind;
      readonly isOpen: boolean;
      readonly found: number;
      readonly total: number;
    }
  /** Un remoto, anche se non se n'è ancora scaricato nulla. */
  | {
      readonly kind: 'remote';
      readonly key: string;
      readonly name: string;
      /** Manca se il remoto non c'è più, e ne sono rimasti solo i branch. */
      readonly url: string | null;
      readonly isOpen: boolean;
      readonly isEmpty: boolean;
      /** Suoi branch e tag che non si scaricano, perché qui non si potrebbero ricordare. */
      readonly leftOut: readonly LeftOutName[];
    }
  | {
      readonly kind: 'folder';
      readonly key: string;
      readonly name: string;
      readonly depth: number;
      readonly isOpen: boolean;
    }
  | {
      readonly kind: 'reference';
      readonly key: string;
      readonly label: string;
      readonly depth: number;
      readonly item: ReferenceItem;
    };

export interface PanelOptions {
  /** Testo che i nomi devono contenere, in minuscolo. Vuoto se non si sta cercando. */
  readonly filter: string;
  /** Sezioni e cartelle che l'utente ha aperto o chiuso rispetto all'inizio. */
  readonly toggled: ReadonlySet<string>;
}

/** Anche vuote: da qui si aggiunge il primo remoto. */
const ALWAYS_SHOWN: ReadonlySet<SectionKind> = new Set<SectionKind>(['branches', 'remotes']);

/** I tag sono spesso centinaia: la loro sezione parte chiusa. */
const CLOSED_AT_START: ReadonlySet<string> = new Set<SectionKind>(['tags']);

/** Ciò che si sa dei remoti, oltre ai branch già scaricati. */
export type Remotes = Pick<KnownRemotes, 'remotes' | 'leftOut'>;

interface Entry {
  readonly path: readonly string[];
  readonly value: ReferenceItem;
}

/** Righe da mostrare. Durante una ricerca tutto ciò che contiene risultati è aperto. */
export function panelRows(
  references: References,
  remotes: Remotes,
  distances: ReadonlyMap<string, BranchDistance>,
  { filter, toggled }: PanelOptions,
): readonly PanelRow[] {
  const isOpen = (key: string) => filter !== '' || CLOSED_AT_START.has(key) === toggled.has(key);
  return sections(references, distances).flatMap(({ kind, entries }): readonly PanelRow[] => {
    const found = entries.filter(({ value }) => value.name.toLowerCase().includes(filter));
    if (found.length === 0 && (ALWAYS_SHOWN.has(kind) === false || filter !== '')) {
      return [];
    }
    const header: PanelRow = {
      kind: 'section',
      key: kind,
      isOpen: isOpen(kind),
      found: found.length,
      total: entries.length,
    };
    if (header.isOpen === false) {
      return [header];
    }
    const inside =
      kind === 'remotes'
        ? remoteRows(remotes, found, isOpen, filter !== '')
        : treeRows(buildTree(found, `${kind}:`), 1, isOpen);
    return [header, ...inside];
  });
}

/** Una riga per remoto, con sotto i suoi branch. */
function remoteRows(
  { remotes, leftOut }: Remotes,
  found: readonly Entry[],
  isOpen: (key: string) => boolean,
  isFiltering: boolean,
): readonly PanelRow[] {
  const branches = new Map<string, Entry[]>();
  for (const { name } of isFiltering === true ? [] : remotes) {
    branches.set(name, []);
  }
  for (const { path, value } of found) {
    const [remote = '', ...rest] = path;
    const known = branches.get(remote) ?? [];
    known.push({ path: rest, value });
    branches.set(remote, known);
  }
  const urls = new Map(remotes.map(({ name, url }) => [name, url]));
  return [...branches].flatMap(([name, entries]): readonly PanelRow[] => {
    const key = `remotes:${name}/`;
    const remote: PanelRow = {
      kind: 'remote',
      key,
      name,
      url: urls.get(name) ?? null,
      isOpen: isOpen(key),
      isEmpty: entries.length === 0,
      leftOut: leftOut.filter(({ remote }) => remote === name),
    };
    return remote.isOpen === true
      ? [remote, ...treeRows(buildTree(entries, key), 2, isOpen)]
      : [remote];
  });
}

function treeRows(
  nodes: readonly TreeNode<ReferenceItem>[],
  depth: number,
  isOpen: (key: string) => boolean,
): readonly PanelRow[] {
  return nodes.flatMap((node): readonly PanelRow[] => {
    if (node.kind === 'leaf') {
      const { name: label, value: item } = node;
      return [{ kind: 'reference', key: `${item.section}:${item.name}`, label, depth, item }];
    }
    const { name, path: key } = node;
    const folder: PanelRow = { kind: 'folder', key, name, depth, isOpen: isOpen(key) };
    return folder.isOpen === true
      ? [folder, ...treeRows(node.children, depth + 1, isOpen)]
      : [folder];
  });
}

function sections(
  references: References,
  distances: ReadonlyMap<string, BranchDistance>,
): readonly { readonly kind: SectionKind; readonly entries: readonly Entry[] }[] {
  const { head, branches, remoteBranches, workTrees, stashes, tags } = references;
  const current = head.kind === 'branch' ? head.name : null;
  const item = (
    change: Pick<ReferenceItem, 'section' | 'name' | 'commit' | 'subject'>,
  ): ReferenceItem => ({
    branch: null,
    isCurrent: false,
    distance: null,
    workTreeBranch: null,
    ...change,
  });
  return [
    {
      kind: 'branches',
      entries: branches.map(({ name, commit }) => ({
        path: pathOf(name),
        value: {
          ...item({
            section: 'branches',
            name,
            commit,
            subject: { kind: 'local_branch', name, commit, isCurrent: name === current },
          }),
          branch: localReference(name),
          isCurrent: name === current,
          distance: distances.get(name) ?? null,
        },
      })),
    },
    {
      kind: 'remotes',
      entries: remoteBranches.map(({ remote, name, commit }) => ({
        path: [remote, ...pathOf(name)],
        value: {
          ...item({
            section: 'remotes',
            name: `${remote}/${name}`,
            commit,
            subject: { kind: 'remote_branch', remote, name, commit },
          }),
          branch: remoteReference(remote, name),
        },
      })),
    },
    {
      kind: 'workTrees',
      entries: workTrees.map(({ path, branch, commit, isCurrent }) => ({
        path: [path.split(/[\\/]/).at(-1) ?? path],
        value: {
          ...item({
            section: 'workTrees',
            name: path,
            commit,
            subject: { kind: 'work_tree', folder: path, isCurrent },
          }),
          isCurrent,
          workTreeBranch: branch,
        },
      })),
    },
    {
      kind: 'stashes',
      entries: stashes.map(({ commit, message }, index) => ({
        path: [message],
        value: item({
          section: 'stashes',
          name: `stash@{${index}} ${message}`,
          commit,
          subject: { kind: 'stash', commit, message },
        }),
      })),
    },
    {
      kind: 'tags',
      entries: tags.map(({ name, commit }) => ({
        path: pathOf(name),
        value: item({ section: 'tags', name, commit, subject: { kind: 'tag', name, commit } }),
      })),
    },
  ];
}
