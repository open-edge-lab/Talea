import type {
  AnyBranch,
  CommitId,
  CommitSummary,
  Editor,
  IdentityScope,
  KnownEditor,
  KnownIdentity,
  MissingCommits,
  PausedOperation,
  Program,
  QuestionAbout,
  QuestionAnswer,
  Remote,
  RemoteBranch,
  RemoteDifference,
  RemotePlace,
  UndecidedPlace,
} from '../generated/api';
import type { Failure } from '../transport/transport';
import type { ListedFile } from '../workspace/files';
import type { NameProblem } from './names';

/** Ciò che l'utente ha deciso di fare. Restituisce il motivo se non è riuscito. */
type Confirm<Answer extends readonly unknown[] = []> = (
  ...answer: Answer
) => Promise<Failure | null>;

/**
 * Domande che si possono fare prima di una modifica, con ciò che serve a spiegarle.
 *
 * Quelle senza `confirm` chiedono solo un sì: si chiudono subito, e come procede lo dice un avviso. Le
 * altre restano aperte finché non è riuscito, per non perdere ciò che si è scritto.
 */
export type Question =
  | { readonly kind: 'discard'; readonly files: readonly ListedFile[] }
  | { readonly kind: 'discard_lines'; readonly lines: number }
  | { readonly kind: 'discard_all'; readonly files: number }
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
  | { readonly kind: 'amend_pushed'; readonly upstream: string }
  /** Modifiche locali che un'operazione sovrascriverebbe: si propone di metterle da parte. */
  | { readonly kind: 'in_the_way'; readonly files: readonly string[] }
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
  | { readonly kind: 'delete_unmerged'; readonly name: string; readonly commits: number }
  | {
      readonly kind: 'new_tag';
      readonly commit: CommitId;
      readonly check: CheckName;
      readonly confirm: Confirm<[name: string, message: string]>;
    }
  | { readonly kind: 'drop_stash'; readonly message: string }
  | {
      readonly kind: 'new_folder';
      readonly branch: string;
      readonly proposal: string;
      readonly confirm: Confirm<[folder: string]>;
    }
  | { readonly kind: 'remove_folder'; readonly folder: string }
  /** Commit già in un remoto, che l'operazione riscriverebbe o toglierebbe dal branch. */
  | { readonly kind: 'rewrite_published'; readonly commits: number }
  | {
      readonly kind: 'reset_hard';
      readonly commit: CommitId;
      /** Quanti dei commit che escono dal branch sono già in un remoto. */
      readonly published: number;
    }
  | { readonly kind: 'abandon_paused'; readonly paused: PausedOperation['kind'] }
  /** Il commit su cui un'operazione si è fermata resterebbe fuori dal branch. */
  | { readonly kind: 'skip_paused' }
  /** Quale editor usare per i file in conflitto. */
  | {
      readonly kind: 'editor';
      readonly editors: readonly Editor[];
      readonly confirm: Confirm<[editor: KnownEditor]>;
    }
  | {
      readonly kind: 'add_remote';
      /** Nome proposto: per il primo è quello che tutti si aspettano. */
      readonly proposal: string;
      readonly check: CheckName;
      readonly confirm: Confirm<[name: string, address: string]>;
    }
  | {
      readonly kind: 'rename_remote';
      readonly name: string;
      readonly check: CheckName;
      readonly confirm: Confirm<[newName: string]>;
    }
  | {
      readonly kind: 'remote_address';
      readonly remote: Remote;
      readonly confirm: Confirm<[address: string]>;
    }
  | { readonly kind: 'remove_remote'; readonly name: string }
  /** Da quale branch remoto riceve un branch locale. */
  | {
      readonly kind: 'follow_branch';
      readonly name: string;
      /** Quello che segue adesso, come `origin/main`. */
      readonly current: string | null;
      readonly known: readonly RemoteBranch[];
      readonly confirm: Confirm<[followed: AnyBranch | null]>;
    }
  /** Nel branch remoto non ci sono più dei commit che si erano già ricevuti. */
  | {
      readonly kind: 'remote_rewritten';
      readonly commits: readonly CommitSummary[];
      /** Quanti commit suoi ha l'utente, dopo quelli. */
      readonly own: number;
      /** Unisce lo stesso: quei commit tornerebbero. */
      readonly merge: () => void;
    }
  /** Ciò che si invia andrebbe a degli indirizzi che l'utente non ha ancora visto. */
  | { readonly kind: 'destination'; readonly remote: Remote; readonly confirm: Confirm }
  /** Dove inviare un branch la prima volta. */
  | {
      readonly kind: 'publish';
      readonly choice: UndecidedPlace;
      readonly known: readonly RemoteBranch[];
      readonly confirm: Confirm<[to: RemotePlace]>;
    }
  /** Nel remoto ci sono dei commit che inviando si perderebbero. */
  | { readonly kind: 'pull_first'; readonly missing: MissingCommits }
  | {
      readonly kind: 'overwrite_remote';
      readonly difference: RemoteDifference;
      /** Unisce le due versioni, invece di sceglierne una. */
      readonly merge: () => void;
    }
  | {
      readonly kind: 'delete_remote_branch';
      readonly remote: string;
      readonly name: string;
      readonly onlyThere: MissingCommits;
    }
  | { readonly kind: 'delete_remote_tag'; readonly name: string }
  /** Ciò che serve per collegarsi a un server. */
  | {
      readonly kind: 'network';
      readonly about: QuestionAbout;
      readonly confirm: Confirm<[answer: QuestionAnswer]>;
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
