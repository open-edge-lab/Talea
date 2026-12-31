import type { ChangeKind, ConflictKind, GitDanger } from '../generated/api';
import type { Appearance } from '../theme';
import type { ClosingQuestion } from '../transport/tauri';
import type { Failure } from '../transport/transport';
import type { AccountMessages } from './accounts/messages';
import type { ChangingMessages } from './changing/messages';
import type { CloningMessages } from './cloning/messages';
import type { ConflictMessages } from './conflicts/messages';
import type { Dates } from './dates';
import type { ErrorMessages } from './errors/messages';
import type { LogMessages } from './log/messages';
import type { RemoteMessages } from './remotes/messages';
import type { RequestMessages } from './requests/messages';
import type { SendingMessages } from './sending/messages';

/** Tutti i testi dell'interfaccia: una lingua a cui ne manchi uno non compila. */
export interface Messages {
  readonly tagline: string;
  readonly connecting: string;
  readonly signedOut: {
    readonly title: string;
    /** `command` è il comando da eseguire nel terminale. */
    readonly instructions: (command: string) => string;
  };
  readonly git: {
    readonly version: (version: string) => string;
    readonly danger: Readonly<Record<GitDanger, (version: string) => string>>;
  };
  readonly open: {
    readonly label: string;
    readonly placeholder: string;
    readonly submit: string;
    readonly chooseFolder: string;
    readonly opening: string;
  };
  readonly recent: {
    readonly title: string;
    readonly forget: string;
  };
  readonly hiddenCharacter: string;
  readonly crash: {
    readonly title: string;
    readonly explanation: string;
    readonly restart: string;
  };
  readonly trust: {
    readonly sleepingFilters: string;
    /** Precede l'elenco dei comandi. */
    readonly onlyYourPrograms: string;
    readonly trust: string;
    readonly trusted: string;
    readonly distrust: string;
  };
  readonly toolbar: {
    readonly toggleReferences: string;
    readonly openAnother: string;
    readonly goToHead: string;
    readonly refresh: string;
  };
  readonly settings: {
    readonly title: string;
    readonly language: string;
    readonly appearance: string;
    readonly appearances: Readonly<Record<Appearance, string>>;
    readonly close: string;
  };
  readonly head: {
    readonly detached: (commit: string) => string;
    readonly unborn: (branch: string) => string;
  };
  readonly graph: {
    readonly title: string;
    readonly columns: {
      readonly references: string;
      readonly graph: string;
      readonly message: string;
      readonly author: string;
      readonly date: string;
    };
    readonly labelKinds: Readonly<Record<'local' | 'remote' | 'tag', string>>;
    /** Riga delle modifiche non ancora in un commit. */
    readonly changes: (files: number) => string;
    readonly noCommits: string;
    readonly noMatches: string;
  };
  readonly references: {
    readonly title: string;
    readonly find: string;
    readonly sections: Readonly<
      Record<'branches' | 'remotes' | 'workTrees' | 'stashes' | 'tags', string>
    >;
    readonly found: (found: number, total: number) => string;
    readonly isolate: string;
    readonly showAll: string;
    readonly hide: string;
    readonly show: string;
    readonly distance: (ahead: number, behind: number) => string;
  };
  readonly search: {
    readonly label: string;
    readonly placeholder: string;
    readonly filters: string;
    readonly author: string;
    readonly anyAuthor: string;
    readonly period: string;
    readonly anyPeriod: string;
    readonly lastDays: (days: number) => string;
    readonly path: string;
    readonly searching: string;
    readonly matches: (count: number) => string;
    readonly previous: string;
    readonly next: string;
    readonly display: string;
    readonly highlight: string;
    readonly onlyMatches: string;
    readonly only: (branch: string) => string;
    readonly hiddenBranches: (count: number) => string;
    readonly clear: string;
  };
  readonly details: {
    readonly title: string;
    readonly loading: string;
    readonly author: string;
    readonly committer: string;
    readonly date: string;
    readonly copyId: string;
    readonly copied: string;
    readonly copyFailed: string;
    readonly parents: (count: number) => string;
    readonly noParents: string;
    readonly stashedOn: string;
    readonly changedFiles: (count: number) => string;
    readonly noFiles: string;
    readonly localChanges: string;
    readonly clean: string;
  };
  readonly sections: {
    readonly conflicted: string;
    readonly staged: string;
    readonly unstaged: string;
  };
  readonly changes: Readonly<Record<ChangeKind['kind'] | 'untracked', string>>;
  readonly conflicts: Readonly<Record<ConflictKind, string>>;
  readonly renamedFrom: (path: string) => string;
  readonly changing: ChangingMessages;
  readonly log: LogMessages;
  readonly accounts: AccountMessages;
  readonly remotes: RemoteMessages;
  readonly requests: RequestMessages;
  readonly conflictEditor: ConflictMessages;
  readonly cloning: CloningMessages;
  /** Domanda a chi chiude la finestra con qualcosa che non ha salvato. */
  readonly closing: ClosingQuestion;
  readonly sending: SendingMessages;
  readonly difference: {
    readonly title: string;
    readonly back: string;
    readonly fileHistory: string;
    readonly fileHistoryHint: string;
    readonly display: string;
    readonly unified: string;
    readonly sideBySide: string;
    readonly loading: string;
    readonly binary: string;
    readonly tooLarge: string;
    readonly sameContent: string;
    readonly sameAsLast: string;
    readonly expand: (lines: number) => string;
    readonly noFinalNewline: string;
  };
  readonly footer: {
    readonly reading: (commits: string) => string;
    readonly commits: (commits: string) => string;
    readonly move: string;
    readonly open: string;
    readonly back: string;
    readonly search: string;
    /** Nell'editor dei conflitti. */
    readonly nextClash: string;
    readonly save: string;
  };
  readonly failures: Readonly<Record<Exclude<Failure['kind'], 'engine'>, string>>;
  readonly errors: ErrorMessages;
  readonly technicalDetails: string;
  readonly requestId: (id: string) => string;
  readonly dates: Dates;
  readonly number: (value: number) => string;
  /** Quantità di dati, come "1,2 MB". */
  readonly bytes: (value: number) => string;
}
