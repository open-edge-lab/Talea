import type { UndoLabel } from '../../generated/api';
import type { ChangingMessages } from './messages';

const RECOVERABLE = 'Finché Talea resta aperta puoi tornare indietro con Annulla.';

/** Completa la frase "Annulla: …". */
function nameOf(change: UndoLabel): string {
  switch (change.kind) {
    case 'commit':
      return `commit «${change.subject}»`;
    case 'amend':
      return 'modifica dell’ultimo commit';
    case 'discard':
      return change.files === 1
        ? 'modifiche scartate in un file'
        : `modifiche scartate in ${change.files} file`;
    case 'discard_lines':
      return change.lines === 1 ? 'riga scartata' : `${change.lines} righe scartate`;
    case 'branch_created':
      return `creazione del branch ${change.name}`;
    case 'switched':
      return `passaggio a ${change.to}`;
    case 'branch_renamed':
      return `nuovo nome del branch ${change.to}`;
    case 'branch_deleted':
      return `eliminazione del branch ${change.name}`;
    case 'tag_created':
      return `creazione del tag ${change.name}`;
    case 'tag_deleted':
      return `eliminazione del tag ${change.name}`;
    case 'stashed':
      return 'modifiche messe da parte';
    case 'stash_applied':
    case 'stash_popped':
      return 'modifiche riprese dallo stash';
    case 'stash_dropped':
      return 'eliminazione dello stash';
    case 'work_tree_added':
      return `cartella ${change.folder}`;
    case 'work_tree_removed':
      return `eliminazione della cartella ${change.folder}`;
  }
}

function describeDone(change: UndoLabel): string {
  switch (change.kind) {
    case 'commit':
      return 'Commit creato';
    case 'amend':
      return 'Ultimo commit modificato';
    case 'discard':
    case 'discard_lines':
      return 'Modifiche scartate';
    case 'branch_created':
      return `Branch ${change.name} creato`;
    case 'switched':
      return `Ora sei su ${change.to}`;
    case 'branch_renamed':
      return `Ora il branch si chiama ${change.to}`;
    case 'branch_deleted':
      return `Branch ${change.name} eliminato`;
    case 'tag_created':
      return `Tag ${change.name} creato`;
    case 'tag_deleted':
      return `Tag ${change.name} eliminato`;
    case 'stashed':
      return 'Modifiche messe da parte: le trovi in Stash';
    case 'stash_applied':
    case 'stash_popped':
      return 'Modifiche riprese';
    case 'stash_dropped':
      return 'Stash eliminato';
    case 'work_tree_added':
      return 'Branch aperto in un’altra cartella';
    case 'work_tree_removed':
      return 'Cartella eliminata';
  }
}

export const changingIt: ChangingMessages = {
  files: {
    stage: 'Metti in stage',
    unstage: 'Togli dallo stage',
    discard: 'Scarta le modifiche',
    stageAll: 'Tutto in stage',
    unstageAll: 'Togli tutto',
    discardAll: 'Scarta tutto',
    nothingStaged: 'Niente in stage: il commit prenderebbe tutto.',
    everythingStaged: 'Tutto è in stage.',
  },
  lines: {
    hint: 'Fai clic su una riga per sceglierla, con Maiusc per sceglierne più di una',
    chosen: (count) => (count === 1 ? '1 riga scelta' : `${count} righe scelte`),
    clear: 'Togli la scelta',
    discard: 'Scarta',
    stageFile: 'Metti il file in stage',
    unstageFile: 'Togli il file dallo stage',
  },
  commit: {
    subject: 'Titolo del commit',
    subjectHint: 'Che cosa cambia',
    subjectLength: (length, longest) => `Titolo: ${length} / ${longest}`,
    body: 'Descrizione del commit',
    bodyHint: 'Perché, se serve',
    amend: 'Modifica l’ultimo commit',
    commitAll: 'Commit di tutto',
    commitFiles: (files) => `Commit di ${files} file`,
    running: 'Commit in corso…',
    interrupt: 'Interrompi',
    refused: 'Un hook ha rifiutato il commit:',
    refusedInSilence: 'Un hook ha rifiutato il commit, senza dire perché.',
    nothingStaged: 'Nel frattempo i file sono tornati com’erano: non c’è nulla da registrare.',
  },
  undo: {
    button: 'Annulla',
    nothing: 'Niente da annullare',
    next: (change) => `Annulla: ${nameOf(change)}`,
  },
  notices: {
    done: describeDone,
    undone: (change) => `Annullato: ${nameOf(change)}`,
    interrupted: 'Commit interrotto: non è cambiato nulla',
    close: 'Chiudi',
  },
  questions: {
    recoverable: RECOVERABLE,
    discard: {
      title: (files, first) =>
        files === 1
          ? `Scartare le modifiche a ${first}?`
          : `Scartare le modifiche a ${files} file?`,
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
      title: 'Questo repository avvia dei suoi programmi',
      explanation: 'Finora Talea lo ha solo letto. Modificandolo, Git potrà avviare anche questi:',
      areChanged: 'Nel frattempo sono cambiati: ricontrollali prima di decidere.',
      hint: 'Te lo chiedo una volta sola, e di nuovo se i programmi cambiano.',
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
      },
      yes: 'Mi fido, procedi',
      no: 'Non modificare',
    },
    identity: {
      title: 'Con quale nome firmi i commit?',
      explanation:
        'Git non conosce ancora il tuo nome e la tua email, che compaiono in ogni commit.',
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
  },
};
