import type { HiddenTrait } from '../../conflicts/endings';
import type { PausedOperation, WholeReason } from '../../generated/api';

/** Come presentare le due versioni di un conflitto, accanto ai loro nomi. */
export interface SideRoles {
  readonly ours: string;
  readonly theirs: string;
}

/** Testi dell'editor dei conflitti. */
export interface ConflictMessages {
  readonly title: string;
  readonly loading: string;
  readonly position: (current: number, count: number) => string;
  readonly previous: string;
  readonly next: string;
  /** Come sopra, con il tasto che fa la stessa cosa. */
  readonly previousHint: string;
  readonly nextHint: string;
  readonly restart: string;
  readonly restartHint: string;
  /** `stash` per le modifiche riprese da uno stash. */
  readonly roles: Readonly<Record<PausedOperation['kind'] | 'stash', SideRoles>>;
  readonly takeAll: string;
  readonly takeAllHint: string;
  readonly takeAllFrom: (name: string) => string;
  readonly take: string;
  /** Al posto di {@link take}, se da quella parte le righe sono state tolte. */
  readonly takeRemoval: string;
  /** Né le righe di una parte né quelle dell'altra. */
  readonly takeNone: string;
  readonly takeLine: string;
  readonly leaveLine: string;
  /** Mostra com'erano quelle righe prima che le due parti le cambiassero. */
  readonly before: string;
  readonly wasNothing: string;
  readonly result: string;
  readonly resultHint: string;
  readonly undecided: string;
  readonly noLines: string;
  /** Nome di un pezzo del risultato, per chi non lo vede. */
  readonly resultOfClash: (number: number) => string;
  readonly resultFrom: (line: number) => string;
  readonly left: (count: number) => string;
  readonly save: string;
  readonly saving: string;
  readonly saveHint: string;
  readonly writtenByHand: string;
  readonly resolvedByHand: string;
  /** `how` dice quale versione si è tenuta. */
  readonly alreadyResolved: (how: string) => string;
  readonly showFile: string;
  /** L'operazione è finita altrove, e qui è rimasto qualcosa che non è stato salvato. */
  readonly gone: string;
  readonly copyResult: string;
  readonly copied: string;
  readonly notCopied: string;
  /** Al posto delle versioni che si guardavano ce ne sono altre. */
  readonly versionsChanged: string;
  readonly unwritable: (characters: string) => string;
  readonly hiddenInResult: string;
  /** Come sopra, ma li ha scritti l'utente: nelle versioni non ci sono. */
  readonly hiddenInWritten: string;
  /** Le righe che solo una delle due parti ha cambiato. */
  readonly onlyIn: (name: string) => string;
  /** Accanto a una versione: ciò che la distingue dall'altra e non si vede. */
  readonly traits: Readonly<Record<HiddenTrait, string>>;
  readonly mixedEndings: string;
  readonly onlyEnding: (ending: string) => string;
  /** Ci sono dei ritorni a capo che un campo di testo cambierebbe. */
  readonly notEditable: string;
  readonly whole: Readonly<Record<Exclude<WholeReason, 'removed'>, string>>;
  readonly removed: (by: string, other: string) => string;
  /** Tolto da tutte e due le parti, o rinominato in due modi. */
  readonly removedByBoth: string;
  /** Un file che si trova da una parte sola. */
  readonly fileOnlyIn: (name: string) => string;
  readonly chooseAgain: (how: string) => string;
  readonly wholeWrittenByHand: string;
  readonly keepFile: string;
  /** Per un file che si trova da una parte sola. */
  readonly keepIt: string;
  readonly deleteFile: string;
}
