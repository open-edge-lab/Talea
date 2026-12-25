import type { ChangeKind, ConflictKind, ErrorCode } from '../generated/api';
import type { Failure } from '../transport/transport';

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
    readonly unsafeClone: (version: string) => string;
  };
  readonly open: {
    readonly label: string;
    readonly placeholder: string;
    readonly submit: string;
    readonly chooseFolder: string;
    readonly opening: string;
  };
  readonly status: {
    readonly refresh: string;
    readonly loading: string;
    readonly clean: string;
    readonly detached: (commit: string) => string;
    readonly unborn: (branch: string) => string;
    readonly tracked: (upstream: string, ahead: number, behind: number) => string;
    readonly gone: (upstream: string) => string;
    readonly stashes: (count: number) => string;
    readonly renamedFrom: (path: string) => string;
    /** Etichetta di un file non ancora tracciato. */
    readonly untrackedFile: string;
    readonly bare: string;
  };
  readonly sections: {
    readonly conflicted: string;
    readonly staged: string;
    readonly unstaged: string;
    readonly untracked: string;
  };
  readonly changes: Readonly<Record<ChangeKind['kind'], string>>;
  readonly conflicts: Readonly<Record<ConflictKind, string>>;
  readonly failures: Readonly<Record<Exclude<Failure['kind'], 'engine'>, string>>;
  readonly errors: Readonly<Record<ErrorCode, string>>;
  readonly technicalDetails: string;
  readonly requestId: (id: string) => string;
}
