import type { UndoLabel } from '../../generated/api';

/** Testi di una domanda: che cosa succede, e che cosa resta com'è se si rinuncia. */
interface Answers {
  readonly yes: string;
  readonly no: string;
}

/** Testi per le modifiche a un repository. */
export interface ChangingMessages {
  readonly files: {
    readonly stage: string;
    readonly unstage: string;
    readonly discard: string;
    readonly stageAll: string;
    readonly unstageAll: string;
    readonly discardAll: string;
    readonly nothingStaged: string;
    readonly everythingStaged: string;
  };
  readonly lines: {
    readonly hint: string;
    readonly chosen: (count: number) => string;
    readonly clear: string;
    readonly discard: string;
    readonly stageFile: string;
    readonly unstageFile: string;
  };
  readonly commit: {
    readonly subject: string;
    readonly subjectHint: string;
    readonly subjectLength: (length: number, longest: number) => string;
    readonly body: string;
    readonly bodyHint: string;
    readonly amend: string;
    readonly commitAll: string;
    readonly commitFiles: (files: number) => string;
    readonly running: string;
    readonly interrupt: string;
    readonly refused: string;
    /** L'hook non ha scritto nulla. */
    readonly refusedInSilence: string;
    readonly nothingStaged: string;
  };
  readonly undo: {
    readonly button: string;
    readonly nothing: string;
    readonly next: (change: UndoLabel) => string;
  };
  readonly notices: {
    readonly done: (change: UndoLabel) => string;
    readonly undone: (change: UndoLabel) => string;
    readonly interrupted: string;
    readonly close: string;
  };
  readonly questions: {
    readonly recoverable: string;
    readonly discard: Answers & {
      readonly title: (files: number, first: string) => string;
      readonly changed: string;
      readonly added: string;
      readonly mixed: string;
    };
    readonly discardLines: Answers & {
      readonly title: (lines: number) => string;
      readonly explanation: string;
    };
    readonly discardAll: Answers & {
      readonly title: string;
      readonly explanation: (files: number) => string;
    };
    readonly trust: Answers & {
      readonly title: string;
      readonly explanation: string;
      readonly areChanged: string;
      readonly hint: string;
      /** Quando partono gli hook più comuni, per nome. */
      readonly moments: Readonly<Record<string, string>>;
    };
    readonly identity: Answers & {
      readonly title: string;
      readonly explanation: string;
      readonly name: string;
      readonly email: string;
      readonly everywhere: string;
    };
    readonly amendPushed: Answers & {
      readonly title: string;
      readonly explanation: (upstream: string) => string;
    };
  };
}
