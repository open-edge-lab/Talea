import type { ConflictMessages } from './messages';

export const conflictsIt: ConflictMessages = {
  title: 'Editor dei conflitti',
  loading: 'Leggo le due versioni…',
  position: (current, count) => `Scontro ${current} di ${count}`,
  previous: 'Scontro precedente',
  next: 'Scontro successivo',
  previousHint: 'Scontro precedente (Alt+↑)',
  nextHint: 'Scontro successivo (Alt+↓)',
  restart: 'Ricomincia',
  restartHint: 'Toglie ciò che hai scelto e scritto in questo file',
  roles: {
    merge: { ours: 'il tuo branch', theirs: 'quello che unisci' },
    rebase: { ours: 'da dove riparti', theirs: 'i tuoi commit' },
    cherry_pick: { ours: 'il tuo branch', theirs: 'il commit che copi' },
    revert: { ours: 'il tuo branch', theirs: 'senza il commit che annulli' },
    apply_patches: { ours: 'il tuo branch', theirs: 'la patch' },
    work_return: { ours: 'dal remoto', theirs: 'non ancora in un commit' },
    stash: { ours: 'il tuo branch', theirs: 'le modifiche che riprendi' },
  },
  takeAll: 'Prendi tutto',
  takeAllHint: 'Dove non si scontrano, le due versioni sono già unite',
  takeAllFrom: (name) => `Prendi tutto da ${name}`,
  take: 'Prendi queste righe',
  takeRemoval: 'Togli queste righe',
  takeNone: 'Nessuna delle due',
  takeLine: 'Prendi solo questa riga',
  leaveLine: 'Lascia questa riga',
  before: 'Com’era prima',
  wasNothing: 'Qui non c’era nulla.',
  result: 'Risultato',
  resultHint: 'puoi scriverci',
  undecided: 'Da decidere: prendi le righe qui sopra, o scrivi',
  noLines: 'Nessuna riga: qui si tolgono',
  resultOfClash: (number) => `Risultato dello scontro ${number}`,
  resultFrom: (line) => `Risultato dalla riga ${line}`,
  left: (count) => {
    if (count === 0) {
      return 'Ogni scontro è deciso.';
    }
    return count === 1 ? 'Resta uno scontro da decidere.' : `Restano ${count} scontri da decidere.`;
  },
  save: 'Salva e segna come risolto',
  saving: 'Salvo…',
  saveHint: 'Ctrl+Invio',
  writtenByHand:
    'In questo file c’è già qualcosa scritto a mano. Salvando qui lo sostituisci, e Annulla lo rimette.',
  resolvedByHand:
    'Già risolto con un testo tuo. Salvando qui lo sostituisci, e Annulla lo rimette.',
  alreadyResolved: (how) =>
    `Già risolto: ${how}. Salvando qui lo sostituisci, e Annulla lo rimette.`,
  showFile: 'Guarda il file com’è',
  gone: 'Questo file non è più in conflitto. Ciò che hai scelto e scritto qui non è stato salvato: se ti serve, copialo.',
  copyResult: 'Copia il risultato',
  copied: 'Copiato',
  notCopied: 'Non è stato possibile copiare il risultato.',
  versionsChanged:
    'Le versioni di questo file sono cambiate: ciò che avevi scelto e scritto valeva per quelle di prima.',
  unwritable: (characters) =>
    `Questo file non è in UTF-8, e nella sua codifica non esiste ${characters}. Per salvare scrivilo in un altro modo.`,
  hiddenInResult: 'Qui ci sono dei caratteri invisibili: le versioni in alto mostrano dove.',
  hiddenInWritten:
    'Fra ciò che hai scritto ci sono dei caratteri invisibili, che cambiano l’ordine in cui si legge.',
  onlyIn: (name) => `Cambiato da una parte sola: ${name}`,
  traits: {
    lf: 'a capo LF',
    crlf: 'a capo CRLF',
    mixed: 'a capo LF e CRLF',
    no_final_newline: 'senza a capo alla fine',
    byte_order_mark: 'comincia con un BOM',
  },
  mixedEndings: 'Il risultato va a capo in due modi.',
  onlyEnding: (ending) => `Tutto ${ending}`,
  notEditable:
    'Qui delle righe vanno a capo in un modo antico, che non si può modificare: prendile da una versione, o usa il tuo editor.',
  whole: {
    binary: 'Non è un file di testo: si sceglie una versione intera.',
    too_large:
      'Questo file è troppo grande per unirlo riga per riga: si sceglie una versione intera.',
    not_a_file:
      'È un collegamento o un altro repository, non un file: si sceglie una versione intera.',
    pointer:
      'Git LFS tiene questo file altrove, e qui ci sono solo le poche righe che lo indicano: si sceglie una versione intera.',
    kept_whole:
      'Le impostazioni di questo repository dicono di non unire questo file riga per riga: si sceglie una versione intera.',
  },
  removed: (by, other) => `${by} ha eliminato questo file, ${other} lo ha cambiato.`,
  removedByBoth: 'Le due parti hanno tolto questo file, o lo hanno rinominato in due modi diversi.',
  fileOnlyIn: (name) => `Questo file c’è solo in ${name}.`,
  chooseAgain: (how) => `Già risolto: ${how}. Puoi ancora cambiare idea.`,
  wholeWrittenByHand:
    'Nel file c’è già qualcosa scritto a mano. Scegliendo una versione lo sostituisci, e Annulla lo rimette.',
  keepFile: 'Tieni il file con le modifiche',
  keepIt: 'Tienilo',
  deleteFile: 'Eliminalo',
};
