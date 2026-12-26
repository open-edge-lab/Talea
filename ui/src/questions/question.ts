import type {
  CommitId,
  Editor,
  IdentityScope,
  KnownEditor,
  KnownIdentity,
  PausedOperation,
  Program,
} from '../generated/api';
import type { Failure } from '../transport/transport';
import type { ListedFile } from '../workspace/files';
import type { NameProblem } from './names';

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
  | { readonly kind: 'amend_pushed'; readonly upstream: string; readonly confirm: Confirm }
  /** Modifiche locali che un'operazione sovrascriverebbe: si propone di metterle da parte. */
  | {
      readonly kind: 'in_the_way';
      readonly files: readonly string[];
      readonly confirm: Confirm;
    }
  | {
      readonly kind: 'new_branch';
      readonly start: CommitId;
      readonly check: CheckName;
      readonly confirm: Confirm<[name: string, isSwitching: boolean]>;
    }
  | {
      readonly kind: 'rename_branch';
      readonly name: string;
      readonly check: CheckName;
      readonly confirm: Confirm<[newName: string]>;
    }
  /** Dei commit si trovano soltanto in quel branch. */
  | {
      readonly kind: 'delete_unmerged';
      readonly name: string;
      readonly commits: number;
      readonly confirm: Confirm;
    }
  | {
      readonly kind: 'new_tag';
      readonly commit: CommitId;
      readonly check: CheckName;
      readonly confirm: Confirm<[name: string, message: string]>;
    }
  | { readonly kind: 'drop_stash'; readonly message: string; readonly confirm: Confirm }
  | {
      readonly kind: 'new_folder';
      readonly branch: string;
      readonly proposal: string;
      readonly confirm: Confirm<[folder: string]>;
    }
  | { readonly kind: 'remove_folder'; readonly folder: string; readonly confirm: Confirm }
  /** Commit già in un remoto, che l'operazione riscriverebbe o toglierebbe dal branch. */
  | { readonly kind: 'rewrite_published'; readonly commits: number; readonly confirm: Confirm }
  | {
      readonly kind: 'reset_hard';
      readonly commit: CommitId;
      /** Quanti dei commit che escono dal branch sono già in un remoto. */
      readonly published: number;
      readonly confirm: Confirm;
    }
  | {
      readonly kind: 'abandon_paused';
      readonly paused: PausedOperation['kind'];
      readonly confirm: Confirm;
    }
  /** Quale editor usare per i file in conflitto. */
  | {
      readonly kind: 'editor';
      readonly editors: readonly Editor[];
      readonly confirm: Confirm<[editor: KnownEditor]>;
    };

/** Problemi che dipendono dagli altri nomi del repository. */
type CheckName = (name: string) => NameProblem | null;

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
