import type { StoreApi } from 'zustand/vanilla';
import type { DraftsStore } from '../conflicts/drafts';
import type {
  BranchDistance,
  CommitDetails,
  CommitId,
  HistoryQuery,
  HistoryView,
  LeftOutName,
  LineCount,
  OpenRequests,
  References,
  Remote,
  Repository,
  WorkTreeStatus,
} from '../generated/api';
import type { HistoryStore } from '../history/history-store';
import type { OpenedRequest } from '../requests/opened-request';
import { LOADING, type Loadable } from '../state/loadable';
import type { Transport } from '../transport/transport';
import type { ListedFile } from './files';

export type Selection =
  | { readonly kind: 'none' }
  /** Modifiche non ancora registrate in un commit. */
  | { readonly kind: 'changes' }
  /** La riga manca se la vista in uso non mostra il commit. */
  | { readonly kind: 'commit'; readonly id: CommitId; readonly row: number | null };

/** Ciò che si guarda al posto del grafo. */
export type Opened =
  | { readonly kind: 'difference'; readonly file: ListedFile }
  /** Un file in conflitto, o già risolto, da comporre riga per riga. */
  | { readonly kind: 'conflict'; readonly path: string };

/** Ciò che si mostra di un commit scelto. */
export interface CommitContents {
  readonly details: CommitDetails;
  readonly files: readonly ListedFile[];
  /** Righe cambiate in ogni file, per percorso. Arrivano dopo: richiedono il contenuto dei file. */
  readonly lineCounts: ReadonlyMap<string, LineCount> | null;
}

/** Condizioni di ricerca, come le ha scelte l'utente. */
export interface SearchCriteria {
  readonly text: string;
  readonly author: string | null;
  /** Restano i commit degli ultimi giorni indicati. */
  readonly days: number | null;
  /** File o cartella che i commit devono cambiare. Vuoto se non conta. */
  readonly path: string;
}

export const NO_CRITERIA: SearchCriteria = { text: '', author: null, days: null, path: '' };

export interface WorkspaceState {
  /** Assente per un repository senza cartella di lavoro. */
  readonly status: Loadable<WorkTreeStatus> | null;
  readonly references: Loadable<References>;
  /** Altri posti in cui si trova il repository, anche se non se n'è ancora scaricato nulla. */
  readonly remotes: readonly Remote[];
  /** I loro branch e tag che non si scaricano, perché qui non si potrebbero ricordare. */
  readonly leftOut: readonly LeftOutName[];
  /** Vero da quando si sa quali sono i remoti, o che non si riesce a saperlo. */
  readonly areRemotesKnown: boolean;
  /** Remoto a cui si invia, se non è quello da cui si riceve. */
  readonly sendingTo: string | null;
  /** Distanza di ogni branch locale da quello che segue. */
  readonly distances: ReadonlyMap<string, BranchDistance>;
  /** Aumenta a ogni rilettura dei file: le differenze aperte vanno rilette. */
  readonly refreshes: number;
  /** Aumenta quando l'utente dà o toglie fiducia al repository. */
  readonly trustChanges: number;

  readonly selection: Selection;
  /** Aumenta quando la riga scelta va portata in vista. */
  readonly reveals: number;
  /** Contenuto del commit scelto. */
  readonly contents: Loadable<CommitContents>;
  readonly opened: Opened | null;

  /** Branch nascosti dal grafo, con il nome completo. */
  readonly hidden: ReadonlySet<string>;
  /** Branch da vedere da solo, con il nome completo. */
  readonly isolated: string | null;
  readonly criteria: SearchCriteria;
  /** Ricerca che corrisponde alle condizioni, o `null` se non ce ne sono. */
  readonly query: HistoryQuery | null;
  readonly isOnlyMatches: boolean;
  /** Righe trovate nella vista in uso, dall'alto. `null` finché non arrivano. */
  readonly matches: readonly number[] | null;

  /** Richieste di unione aperte nel progetto a cui porta il repository, o perché non si conoscono. */
  readonly requests: Loadable<OpenRequests>;
  /** Richiesta raccontata dal pannello di dettaglio, al posto del commit scelto. */
  readonly request: OpenedRequest | null;
}

/** Ciò che serve ai gruppi di azioni sullo stesso repository. */
export interface WorkspaceParts {
  readonly transport: Transport;
  readonly repository: Repository;
  readonly state: StoreApi<WorkspaceState>;
  readonly history: HistoryStore;
  /** Bozze dei conflitti. */
  readonly drafts: DraftsStore;
}

export function initialState(repository: Repository): WorkspaceState {
  return {
    status: repository.layout.kind === 'work_tree' ? LOADING : null,
    references: LOADING,
    remotes: [],
    leftOut: [],
    areRemotesKnown: false,
    sendingTo: null,
    distances: new Map(),
    refreshes: 0,
    trustChanges: 0,
    selection: { kind: 'none' },
    reveals: 0,
    contents: LOADING,
    opened: null,
    hidden: new Set(),
    isolated: null,
    criteria: NO_CRITERIA,
    query: null,
    isOnlyMatches: false,
    matches: null,
    requests: LOADING,
    request: null,
  };
}

/** Vista della storia che corrisponde alle scelte fatte. */
export function viewOf(state: WorkspaceState): HistoryView {
  const { hidden, isolated, query, isOnlyMatches } = state;
  return { hidden: [...hidden].sort(), isolated, only: isOnlyMatches === true ? query : null };
}
