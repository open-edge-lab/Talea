import type { IdentityScope, KnownIdentity, Program } from '../generated/api';
import type { Failure } from '../transport/transport';
import type { ListedFile } from '../workspace/files';

/** Ciò che l'utente ha deciso di fare. Restituisce il motivo se non è riuscito. */
type Confirm<Answer extends readonly unknown[] = []> = (
  ...answer: Answer
) => Promise<Failure | null>;

/** Domande che si possono fare prima di una modifica, con ciò che serve a spiegarle. */
export type Question =
  | {
      readonly kind: 'discard';
      readonly files: readonly ListedFile[];
      readonly confirm: Confirm;
    }
  | { readonly kind: 'discard_lines'; readonly lines: number; readonly confirm: Confirm }
  | { readonly kind: 'discard_all'; readonly files: number; readonly confirm: Confirm }
  | {
      readonly kind: 'trust';
      readonly programs: readonly Program[];
      /** Vero se sono cambiati mentre l'utente decideva. */
      readonly areChanged: boolean;
      readonly confirm: Confirm;
    }
  | {
      readonly kind: 'identity';
      readonly known: KnownIdentity;
      readonly confirm: Confirm<[identity: WrittenIdentity, scope: IdentityScope]>;
    }
  /** L'ultimo commit si trova già in un branch remoto. */
  | { readonly kind: 'amend_pushed'; readonly upstream: string; readonly confirm: Confirm };

export interface WrittenIdentity {
  readonly name: string;
  readonly email: string;
}

/** Domanda in attesa di risposta. */
export interface OpenQuestion {
  /** Diverso per ogni domanda, anche dello stesso tipo. */
  readonly id: number;
  readonly question: Question;
  /** Chiude la domanda. È vero se ciò che l'utente ha deciso è riuscito. */
  readonly close: (isDone: boolean) => void;
}
