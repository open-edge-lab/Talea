import type { QuestionMessages } from './question-messages';

const RECOVERABLE = 'Finché Talea resta aperta puoi tornare indietro con Annulla.';

export const questionsIt: QuestionMessages = {
  recoverable: RECOVERABLE,
  discard: {
    title: (files, first) =>
      files === 1 ? `Scartare le modifiche a ${first}?` : `Scartare le modifiche a ${files} file?`,
    changed: 'Il contenuto torna quello in stage o, se non ce n’è, quello dell’ultimo commit.',
    added: 'Non è mai entrato in un commit, quindi finirà nel cestino.',
    mixed:
      'Il contenuto torna quello di prima. I file mai entrati in un commit finiranno nel cestino.',
    yes: 'Scarta',
    no: 'Tienile',
  },
  discardLines: {
    title: (lines) => (lines === 1 ? 'Scartare questa riga?' : `Scartare queste ${lines} righe?`),
    explanation: 'Tornano com’erano in stage o, se non ci sono, nell’ultimo commit.',
    yes: 'Scarta',
    no: 'Tienile',
  },
  discardAll: {
    title: 'Scartare tutte le modifiche locali?',
    explanation: (files) =>
      `${files === 1 ? 'Un file torna' : `${files} file tornano`} com’era nell’ultimo commit, anche se in stage. Quelli mai entrati in un commit finiranno nel cestino.`,
    yes: 'Scarta tutto',
    no: 'Tienile',
  },
  trust: {
    title: 'Ti fidi di questo repository?',
    explanation:
      'Finora Talea lo ha solo letto. Modificandolo, Git farà anche ciò che ha scelto chi lo ha preparato.',
    programs: 'Programmi che può avviare',
    settings:
      'Impostazioni che possono avviarne altri, farlo lavorare altrove o toccare il tuo lavoro',
    empty: '(nessun valore)',
    areChanged: 'Nel frattempo sono cambiati: ricontrollali prima di decidere.',
    hint: 'Te lo chiedo una volta sola, e di nuovo se qualcosa cambia.',
    moments: {
      'pre-commit': 'Prima di ogni commit',
      'prepare-commit-msg': 'Mentre si prepara il messaggio',
      'commit-msg': 'Dopo aver scritto il messaggio',
      'post-commit': 'Dopo ogni commit',
      'pre-merge-commit': 'Prima di registrare un’unione',
      'post-merge': 'Dopo ogni unione',
      'pre-rebase': 'Prima di ogni rebase',
      'post-rewrite': 'Dopo aver riscritto dei commit',
      'post-checkout': 'Dopo ogni cambio di branch',
      'pre-push': 'Prima di ogni invio',
      'post-index-change': 'A ogni modifica dello stage',
      'reference-transaction': 'A ogni spostamento di un branch',
      hooks: 'Hook che Talea non riesce a leggere',
      rebase: 'Continuando il rebase in pausa',
      sequencer: 'Continuando l’operazione in pausa',
    },
    yes: 'Mi fido, procedi',
    no: 'Non modificare',
  },
  identity: {
    title: 'Con quale nome firmi i commit?',
    explanation: 'Git non conosce ancora il tuo nome e la tua email, che compaiono in ogni commit.',
    name: 'Nome',
    email: 'Email',
    everywhere: 'Usali per tutti i tuoi repository su questo PC',
    yes: 'Salva e crea il commit',
    no: 'Non ora',
  },
  amendPushed: {
    title: 'Modificare un commit già inviato?',
    explanation: (upstream) =>
      `L’ultimo commit è già in ${upstream}. Modificandolo il tuo branch se ne separa, e chi lo ha già scaricato dovrà rimediare.`,
    yes: 'Modificalo lo stesso',
    no: 'Lascialo com’è',
  },
  inTheWay: {
    title: 'Le modifiche locali sono d’intralcio',
    files: 'Verrebbero sovrascritte le modifiche a questi file:',
    others: (count) => (count === 1 ? 'e un altro file' : `e altri ${count} file`),
    explanation:
      'Talea può metterle da parte e rimetterle al loro posto alla fine. Se andassero in conflitto, restano in uno stash.',
    yes: 'Mettile da parte e procedi',
    no: 'Non procedere',
  },
  name: 'Nome',
  problems: {
    empty: 'Scrivi un nome.',
    invalid:
      'Git non ammette questo nome: può contenere caratteri come ~ ^ : ? * o due punti di fila.',
    taken: 'Esiste già, oppure un altro nome non gli lascia posto.',
  },
  newBranch: {
    title: 'Nuovo branch',
    start: (commit) => `Parte da ${commit}`,
    example: 'feature/nome',
    switch: 'Passa subito al nuovo branch',
    yes: 'Crea il branch',
    no: 'Chiudi',
  },
  renameBranch: {
    title: (name) => `Rinomina ${name}`,
    newName: 'Nuovo nome',
    yes: 'Rinomina',
    no: 'Chiudi',
  },
  deleteUnmerged: {
    title: (name) => `Eliminare ${name}?`,
    explanation: (commits) =>
      commits === 1
        ? 'Contiene un commit che non è in nessun altro branch.'
        : `Contiene ${commits} commit che non sono in nessun altro branch.`,
    yes: 'Elimina il branch',
    no: 'Tienilo',
  },
  newTag: {
    title: 'Nuovo tag',
    on: (commit) => `Su ${commit}`,
    example: 'v1.0.0',
    message: 'Messaggio, facoltativo',
    yes: 'Crea il tag',
    no: 'Chiudi',
  },
  dropStash: {
    title: 'Eliminare queste modifiche messe da parte?',
    yes: 'Eliminale',
    no: 'Tienile',
  },
  newFolder: {
    title: (branch) => `Apri ${branch} in un’altra cartella`,
    explanation:
      'Due branch aperti insieme, ognuno nella sua cartella: git li collega allo stesso repository.',
    folder: 'Cartella da creare',
    choose: 'Scegli dove…',
    yes: 'Crea e apri',
    no: 'Chiudi',
  },
  removeFolder: {
    title: 'Eliminare questa cartella?',
    explanation:
      'Il branch resta. Spariscono anche i file che Git ignora, come le configurazioni locali, e Annulla non li può restituire.',
    yes: 'Elimina la cartella',
    no: 'Tienila',
  },
  rewritePublished: {
    title: 'Riscrivere commit già inviati?',
    explanation: (commits) =>
      `${commits === 1 ? 'Un commit è già in un remoto' : `${commits} commit sono già in un remoto`}: chi lo usa si ritroverebbe con due versioni della stessa storia.`,
    yes: 'Procedi comunque',
    no: 'Lascia com’è',
  },
  resetHard: {
    title: (head, commit) => `Riportare ${head} a ${commit} e scartare tutto?`,
    explanation:
      'I commit successivi escono dal branch e le modifiche locali si perdono. Restano solo i file nuovi, mai messi in stage.',
    yes: 'Scarta tutto',
    no: 'Lascia com’è',
  },
  abandonPaused: {
    title: {
      merge: 'Abbandonare l’unione?',
      rebase: 'Abbandonare il rebase?',
      cherry_pick: 'Abbandonare la copia?',
      revert: 'Abbandonare il commit contrario?',
      apply_patches: 'Abbandonare le patch?',
      work_return: 'Annullare il pull?',
    },
    explanation: (paused) =>
      paused === 'work_return'
        ? 'Branch e file tornano com’erano prima. Se hai già scritto qualcosa per unire le due versioni, lo ritrovi in Stash.'
        : 'Il branch torna com’era prima di cominciare. Ciò che hai scritto nei file in conflitto lo ritrovi in Stash, e le altre modifiche locali restano.',
    no: 'Continua a lavorarci',
  },
  skipPaused: {
    title: 'Saltare questo commit?',
    explanation:
      'Le sue modifiche restano fuori dal branch, e le versioni che hai scelto per i suoi conflitti si perdono. Ciò che hai scritto a mano lo ritrovi in Stash, e le altre modifiche locali restano.',
    yes: 'Salta il commit',
    no: 'Continua a lavorarci',
  },
  leaveDrafts: {
    title: 'Andare avanti senza ciò che non hai salvato?',
    explanation:
      'In questi file hai scelto o scritto qualcosa dopo l’ultimo salvataggio. Andando avanti adesso resta fuori.',
    yes: 'Vai avanti',
    no: 'Torna al file',
  },
  editor: {
    title: 'Con quale editor?',
    explanation:
      'In Git non hai scelto un editor, o si apre solo in un terminale. Talea ricorderà quello che scegli.',
    nothingFound:
      'In Git non hai scelto un editor, o si apre solo in un terminale, e non ne ho trovati altri su questo PC.',
    elsewhere: 'Per usarne un altro, indicalo a Git:',
    yes: 'Usa questo',
    no: 'Chiudi',
  },
};
