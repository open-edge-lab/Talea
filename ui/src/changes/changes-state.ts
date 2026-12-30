import type {
  HostingService,
  NextUndo,
  PullOutcome,
  PushOutcome,
  RemoteDeletion,
  TagPushOutcome,
  Transfer,
  UndoLabel,
  Verdict,
  WaitingStashes,
} from '../generated/api';
import type { OpenQuestion } from '../questions/question';
import type { NetworkButton } from '../remotes/network';
import type { Failure } from '../transport/transport';
import type { MessageParts } from './commit-message';

/** Esiti che si raccontano in un altro modo: chi non ha voluto, o che cosa va deciso prima. */
type NotDone = 'rejected' | 'refused' | 'unconfirmed';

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
  | { readonly kind: 'done'; readonly change: UndoLabel }
  | {
      readonly kind: 'undone';
      readonly change: UndoLabel;
      /** Vero se ciò che era stato scritto per risolvere dei conflitti è in uno stash. */
      readonly areChoicesStashed: boolean;
      readonly keptInTrash: readonly string[];
    }
  /** Riuscita, ma qualcosa è rimasto indietro. */
  | {
      readonly kind: 'done_with_remains';
      readonly change: UndoLabel;
      /** Vero se le modifiche locali sono in uno stash. */
      readonly isWorkStashed: boolean;
      /** Commit che nessun branch contiene: nella storia non si vedono più. */
      readonly strayCommits: number;
      /** File di cui la versione di prima è nel cestino: conteneva qualcosa che git non registra. */
      readonly keptInTrash: readonly string[];
      /** Commit del branch di una richiesta che la richiesta non contiene. */
      readonly otherCommits: number;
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
  | { readonly kind: 'conflicts' }
  /** L'operazione in pausa è stata abbandonata. */
  | {
      readonly kind: 'abandoned';
      readonly isWorkStashed: boolean;
      /** Falso se durante la pausa sono stati creati dei commit, che restano. */
      readonly isBranchBack: boolean;
      /** Commit creati durante un rebase in pausa, che ora nessun branch contiene. */
      readonly strayCommits: number;
      /** Vero se ciò che era stato scritto per risolvere i conflitti è in uno stash. */
      readonly areChoicesStashed: boolean;
      /** File rimasti com'erano durante l'operazione, perché li tiene aperti un altro programma. */
      readonly filesLeftBehind: readonly string[];
      readonly keptInTrash: readonly string[];
      /** Vero se si è rinunciato a un pull già riuscito, mentre tornavano le modifiche locali. */
      readonly isPull: boolean;
    }
  | { readonly kind: 'drag_hint' }
  /** Non c'era nulla da fare. */
  | { readonly kind: 'unchanged'; readonly otherCommits: number }
  /** Il commit su cui ci si è fermati non cambia più nulla, e decide l'utente che cosa farne. */
  | { readonly kind: 'nothing_left' }
  /** Un hook non ha permesso un commit. Ciò che ha scritto di solito spiega perché. */
  | { readonly kind: 'refused'; readonly output: string }
  | { readonly kind: 'interrupted' }
  /** Scaricato senza unire nulla. */
  | {
      readonly kind: 'fetched';
      /** Quanti branch non si è riusciti a scrivere qui. */
      readonly notWritten: number;
    }
  | {
      readonly kind: 'pulled';
      readonly outcome: Extract<PullOutcome, { kind: 'done' }>;
      /** Vero se gli altri branch del remoto non sono arrivati. */
      readonly areOthersMissing?: boolean;
    }
  /** Nel remoto non c'era nulla di nuovo. */
  | { readonly kind: 'up_to_date'; readonly areOthersMissing?: boolean }
  /** Dopo un pull gli altri branch del remoto non sono arrivati, e lo si è saputo tardi. */
  | { readonly kind: 'others_missing' }
  /** Scaricato, ma nel frattempo l'utente è passato a un altro branch. */
  | { readonly kind: 'pulled_elsewhere' }
  | { readonly kind: 'automatic_fetch'; readonly isOn: boolean }
  /** Fermato dall'utente. Inviando, il remoto può aver già ricevuto tutto. */
  | { readonly kind: 'network_interrupted'; readonly button: NetworkButton }
  | SendingNotice
  | RequestNotice
  /** Il remoto non ha risposto come ci si aspettava: spesso basta riprovare. */
  | {
      readonly kind: 'network_failed';
      readonly failure: Failure;
      readonly retry: () => Promise<void>;
    }
  | { readonly kind: 'failed'; readonly failure: Failure };

/** Com'è andato ciò che si è inviato a un remoto. */
export type SendingNotice =
  | { readonly kind: 'pushed'; readonly outcome: Extract<PushOutcome, { kind: 'done' }> }
  /** Nel remoto c'era già tutto. */
  | { readonly kind: 'nothing_to_push' }
  | {
      readonly kind: 'tag_pushed';
      readonly name: string;
      readonly remote: string;
      readonly outcome: Exclude<TagPushOutcome['kind'], NotDone>;
    }
  | {
      readonly kind: 'deleted_from_remote';
      readonly name: string;
      readonly outcome: Exclude<RemoteDeletion['kind'], NotDone>;
    }
  /** Un hook ha fermato l'invio, o il server non lo ha accettato. */
  | {
      readonly kind: 'push_refused';
      readonly by: 'hook' | 'server';
      readonly output: string;
    };

/** Com'è andato ciò che si è fatto a una richiesta di unione. */
export type RequestNotice =
  | {
      readonly kind: 'request_created';
      readonly service: HostingService;
      readonly number: number;
      readonly areReviewersAsked: boolean;
    }
  | {
      readonly kind: 'request_reviewed';
      readonly service: HostingService;
      readonly number: number;
      readonly verdict: Verdict;
    }
  | {
      readonly kind: 'request_ready';
      readonly service: HostingService;
      readonly number: number;
    }
  | {
      readonly kind: 'request_merged';
      readonly service: HostingService;
      readonly number: number;
      readonly into: string;
      /** Vero se il branch andava eliminato, e invece è rimasto. */
      readonly isBranchKept: boolean;
    }
  /** Senza un branch non c'è nulla da proporre. */
  | { readonly kind: 'request_needs_branch' }
  /** Si è sul branch in cui le richieste si uniscono. */
  | {
      readonly kind: 'request_from_usual';
      readonly service: HostingService;
      readonly branch: string;
    };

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
  /** Modifiche che Talea ha messo da parte, e che non sono ancora tornate al loro posto. */
  readonly waiting: WaitingStashes;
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
  waiting: { returning: null, leftBehind: null },
  question: null,
  notice: null,
};
