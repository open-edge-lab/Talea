/** Nodo di un albero di nomi: `feature/uno` e `feature/due` stanno nella cartella `feature`. */
export type TreeNode<T> =
  | { readonly kind: 'leaf'; readonly name: string; readonly value: T }
  | {
      readonly kind: 'folder';
      readonly name: string;
      /** `parent` seguito dal percorso, per distinguere cartelle con lo stesso nome. */
      readonly path: string;
      readonly children: readonly TreeNode<T>[];
    };

export interface TreeItem<T> {
  readonly path: readonly string[];
  readonly value: T;
}

/** Un nome più profondo non si legge in un pannello, e migliaia di livelli esaurirebbero lo stack. */
const DEEPEST = 20;

/** Cartelle e nome di un branch o di un tag. Oltre un certo livello restano insieme. */
export function pathOf(name: string): readonly string[] {
  const parts = name.split('/');
  return parts.length <= DEEPEST
    ? parts
    : [...parts.slice(0, DEEPEST - 1), parts.slice(DEEPEST - 1).join('/')];
}

/** Prima i nomi semplici, poi le cartelle, ognuno nell'ordine in cui arriva. */
export function buildTree<T>(
  items: readonly TreeItem<T>[],
  parent: string,
): readonly TreeNode<T>[] {
  const leaves: TreeNode<T>[] = [];
  // Con decine di migliaia di branch, ricopiare l'elenco a ogni aggiunta bloccherebbe la pagina.
  const folders = new Map<string, TreeItem<T>[]>();
  for (const { path, value } of items) {
    const [name = '', ...rest] = path;
    if (rest.length === 0) {
      leaves.push({ kind: 'leaf', name, value });
    } else {
      const folder = folders.get(name) ?? [];
      folder.push({ path: rest, value });
      folders.set(name, folder);
    }
  }
  const nested = [...folders].map(([name, children]): TreeNode<T> => {
    const path = `${parent}${name}/`;
    return joinOnlyFolder({ kind: 'folder', name, path, children: buildTree(children, path) });
  });
  return [...leaves, ...nested];
}

/** Una cartella che ne contiene soltanto un'altra sta sulla stessa riga: `team/ui`. */
function joinOnlyFolder<T>(folder: Extract<TreeNode<T>, { kind: 'folder' }>): TreeNode<T> {
  const [only, ...others] = folder.children;
  return only?.kind === 'folder' && others.length === 0
    ? { ...only, name: `${folder.name}/${only.name}` }
    : folder;
}
