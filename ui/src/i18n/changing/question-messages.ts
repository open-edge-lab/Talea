import type { PausedOperation } from '../../generated/api';
import type { NameProblem } from '../../questions/names';

/** Testi di una domanda: che cosa succede, e che cosa resta com'è se si rinuncia. */
interface Answers {
  readonly yes: string;
  readonly no: string;
}

/** Testi delle domande che si fanno prima di una modifica. */
export interface QuestionMessages {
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
    /** Titoli dei due elenchi. */
    readonly programs: string;
    readonly settings: string;
    /** Al posto di un comando vuoto, che non sempre vuol dire "nessuno". */
    readonly empty: string;
    readonly areChanged: string;
    readonly hint: string;
    /** Quando partono gli hook più comuni e gli altri programmi, per nome. */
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
  readonly inTheWay: Answers & {
    readonly title: string;
    readonly files: string;
    readonly others: (count: number) => string;
    readonly explanation: string;
  };
  /** Campo di un branch o di un tag. */
  readonly name: string;
  readonly problems: Readonly<Record<NameProblem, string>>;
  readonly newBranch: Answers & {
    readonly title: string;
    readonly start: (commit: string) => string;
    readonly example: string;
    readonly switch: string;
  };
  readonly renameBranch: Answers & {
    readonly title: (name: string) => string;
    readonly newName: string;
  };
  readonly deleteUnmerged: Answers & {
    readonly title: (name: string) => string;
    readonly explanation: (commits: number) => string;
  };
  readonly newTag: Answers & {
    readonly title: string;
    readonly on: (commit: string) => string;
    readonly example: string;
    readonly message: string;
  };
  readonly dropStash: Answers & { readonly title: string };
  readonly newFolder: Answers & {
    readonly title: (branch: string) => string;
    readonly explanation: string;
    readonly folder: string;
    readonly choose: string;
  };
  readonly removeFolder: Answers & {
    readonly title: string;
    readonly explanation: string;
  };
  readonly rewritePublished: Answers & {
    readonly title: string;
    readonly explanation: (commits: number) => string;
  };
  readonly resetHard: Answers & {
    readonly title: (head: string, commit: string) => string;
    readonly explanation: string;
  };
  readonly abandonPaused: {
    readonly title: Readonly<Record<PausedOperation['kind'], string>>;
    readonly explanation: (paused: PausedOperation['kind']) => string;
    readonly no: string;
  };
  readonly skipPaused: Answers & {
    readonly title: string;
    readonly explanation: string;
  };
  readonly leaveDrafts: Answers & {
    readonly title: string;
    /** Sopra i nomi dei file. */
    readonly explanation: string;
  };
  readonly editor: Answers & {
    readonly title: string;
    readonly explanation: string;
    readonly nothingFound: string;
    /** Prima del comando con cui sceglierne un altro. */
    readonly elsewhere: string;
  };
}
