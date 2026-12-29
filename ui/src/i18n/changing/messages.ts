import type { UndoLabel } from '../../generated/api';
import type { PausedMessages } from './paused-messages';
import type { QuestionMessages } from './question-messages';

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
    /** Un'operazione in pausa va prima conclusa. */
    readonly paused: string;
    readonly next: (change: UndoLabel) => string;
  };
  readonly notices: {
    readonly done: (change: UndoLabel) => string;
    readonly undone: (change: UndoLabel) => string;
    readonly interrupted: string;
    /** Si aggiunge a ciò che è riuscito, se delle modifiche locali sono rimaste in uno stash. */
    readonly workStashed: string;
    /** Si aggiunge se uno stash è tornato, tranne ciò che di un file era in stage. */
    readonly stagedVersionStashed: string;
    /** Si aggiunge se si è rinunciato a un'operazione, ma non a ciò che si era scritto per risolverne i conflitti. */
    readonly choicesStashed: string;
    readonly filesLeftBehind: (files: readonly string[]) => string;
    /** Si aggiunge se di alcuni file git non registra tutto, e ciò che manca è nel cestino. */
    readonly keptInTrash: (files: readonly string[]) => string;
    /** Si aggiunge a ciò che è riuscito, se dei commit non sono più in nessun branch. */
    readonly strayCommits: (count: number) => string;
    /** Il branch in cui si prova una richiesta ha anche altri commit. */
    readonly otherCommits: (count: number) => string;
    readonly blocked: (files: readonly string[]) => string;
    /** Un'operazione in pausa non può andare avanti, o tornare indietro, finché questi file sono così. */
    readonly stillPaused: (files: readonly string[]) => string;
    /** Lo stesso, fra un commit e l'altro: le modifiche non appartengono a nessuno dei due. */
    readonly commitFirst: (files: readonly string[]) => string;
    /** Il commit su cui ci si è fermati non cambia più nulla. */
    readonly nothingLeft: string;
    readonly conflicts: string;
    readonly abandoned: string;
    /** Durante la pausa sono stati creati dei commit, che restano. */
    readonly abandonedWithCommits: string;
    readonly dragHint: string;
    readonly busy: string;
    /** Non c'era nulla da fare. */
    readonly unchanged: string;
    readonly close: string;
  };
  readonly menus: {
    readonly switchTo: (branch: string) => string;
    /** Crea il branch locale che segue quello remoto, e ci passa. */
    readonly track: (branch: string) => string;
    readonly branchHere: string;
    readonly tagHere: string;
    readonly openElsewhere: string;
    readonly rename: string;
    readonly delete: string;
    readonly deleteTag: string;
    readonly pop: string;
    readonly apply: string;
    readonly dropStash: string;
    readonly openFolder: string;
    readonly removeFolder: string;
    readonly detach: string;
    readonly merge: (branch: string, into: string) => string;
    readonly fastForward: (branch: string, head: string) => string;
    readonly rebase: (branch: string, head: string) => string;
    readonly cherryPick: (head: string) => string;
    readonly revert: string;
    /** Tiene le modifiche. */
    readonly reset: (head: string) => string;
    readonly resetHard: (head: string) => string;
    /** Pulsante che apre il menu di un commit. */
    readonly ofCommit: string;
  };
  readonly toolbar: {
    readonly branch: string;
    readonly branchHint: string;
    readonly stash: string;
    readonly stashHint: string;
  };
  readonly paused: PausedMessages;
  readonly questions: QuestionMessages;
}
