import type { LeftBehind, NextUndo, Transfer, UndoLabel } from '../generated/api';
import type { OpenQuestion } from '../questions/question';
import type { NetworkButton } from '../remotes/network';
import type { Failure } from '../transport/transport';
import type { MessageParts } from './commit-message';

/** Testo del prossimo commit, finché non viene creato. */
export interface CommitDraft extends MessageParts {
  /** Se il commit sostituirà l'ultimo, il testo che c'era prima di deciderlo. */
  readonly setAside: MessageParts | null;
}

export type CommitProgress =
  | { readonly kind: 'idle' }
  | { readonly kind: 'running' }
  /** Un hook lo ha rifiutato. Ciò che ha scritto di solito spiega perché. */
  | { readonly kind: 'refused'; readonly output: string }
  | { readonly kind: 'nothing_staged' }
  | { readonly kind: 'failed'; readonly failure: Failure };

/** Avviso su ciò che è appena successo. */
export type Notice =
  | { readonly kind: 'done' | 'undone'; readonly change: UndoLabel }
  /** Riuscita, ma qualcosa è rimasto indietro. */
  | {
      readonly kind: 'done_with_remains';
      readonly change: UndoLabel;
      /** Vero se le modifiche locali sono in uno stash. */
      readonly isWorkStashed: boolean;
      /** Commit che nessun branch contiene: nella storia non si vedono più. */
      readonly strayCommits: number;
    }
  /** Non è cambiato nulla: queste modifiche locali andrebbero perse. */
  | { readonly kind: 'blocked'; readonly files: readonly string[] }
  /** Un'operazione in pausa resta ferma, finché questi file sono così. */
  | {
      readonly kind: 'still_paused';
      readonly files: readonly string[];
      /** Vero se le loro modifiche vanno registrate in un commit, e non aggiunte a quello in corso. */
      readonly needsCommit: boolean;
    }
  | {
      readonly kind: 'conflicts';
      /** Vero se delle modifiche locali aspettano la fine dell'operazione. */
      readonly isWorkWaiting: boolean;
    }
  /** L'operazione in pausa è stata abbandonata. */
  | {
      readonly kind: 'abandoned';
      readonly isWorkStashed: boolean;
      /** Falso se durante la pausa sono stati creati dei commit, che restano. */
      readonly isBranchBack: boolean;
      /** Commit creati durante un rebase in pausa, che ora nessun branch contiene. */
      readonly strayCommits: number;
    }
  | { readonly kind: 'drag_hint' }
  /** Non c'era nulla da fare. */
  | { readonly kind: 'unchanged' }
  /** Il commit su cui ci si è fermati non cambia più nulla, e decide l'utente che cosa farne. */
  | { readonly kind: 'nothing_left' }
  /** Un hook non ha permesso un commit. Ciò che ha scritto di solito spiega perché. */
  | { readonly kind: 'refused'; readonly output: string }
  | { readonly kind: 'interrupted' }
  /** Scaricato senza unire nulla. */
  | { readonly kind: 'fetched' }
  | { readonly kind: 'network_interrupted' }
  /** Il remoto non ha risposto come ci si aspettava: spesso basta riprovare. */
  | {
      readonly kind: 'network_failed';
      readonly failure: Failure;
      readonly retry: () => Promise<void>;
    }
  | { readonly kind: 'failed'; readonly failure: Failure };

/** Lavoro in rete chiesto da questa pagina. */
export interface RunningNetwork {
  readonly button: NetworkButton;
  /** Manca finché l'altro computer non risponde. */
  readonly transfer: Transfer | null;
}

/** Che cosa sta facendo l'utente, oltre a ciò che dice il repository. */
export interface ChangesState {
  readonly draft: CommitDraft;
  readonly commit: CommitProgress;
  /** Vero mentre un'operazione in pausa va avanti. */
  readonly isResuming: boolean;
  /** Vero se una modifica sta impiegando più del solito. */
  readonly isBusy: boolean;
  readonly network: RunningNetwork | null;
  /** Ciò che Annulla riporterebbe indietro. Manca se ora non si può annullare nulla. */
  readonly undo: NextUndo | null;
  /** Modifiche che Talea aveva messo da parte e che nessuno ha ancora rimesso a posto. */
  readonly leftBehind: LeftBehind | null;
  readonly question: OpenQuestion | null;
  readonly notice: Notice | null;
}

export const EMPTY_DRAFT: CommitDraft = { subject: '', body: '', setAside: null };

export const INITIAL_CHANGES: ChangesState = {
  draft: EMPTY_DRAFT,
  commit: { kind: 'idle' },
  isResuming: false,
  isBusy: false,
  network: null,
  undo: null,
  leftBehind: null,
  question: null,
  notice: null,
};
