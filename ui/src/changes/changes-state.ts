import type { UndoLabel } from '../generated/api';
import type { OpenQuestion } from '../questions/question';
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
  | { readonly kind: 'interrupted' }
  | { readonly kind: 'failed'; readonly failure: Failure };

/** Che cosa sta facendo l'utente, oltre a ciò che dice il repository. */
export interface ChangesState {
  readonly draft: CommitDraft;
  readonly commit: CommitProgress;
  /** Ciò che Annulla riporterebbe indietro. */
  readonly undo: UndoLabel | null;
  readonly question: OpenQuestion | null;
  readonly notice: Notice | null;
}

export const EMPTY_DRAFT: CommitDraft = { subject: '', body: '', setAside: null };

export const INITIAL_CHANGES: ChangesState = {
  draft: EMPTY_DRAFT,
  commit: { kind: 'idle' },
  undo: null,
  question: null,
  notice: null,
};
