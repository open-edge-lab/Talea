import { accountsIt } from './accounts/it';
import { createBytes } from './bytes';
import { changingIt } from './changing/it';
import { cloningIt } from './cloning/it';
import { conflictsIt } from './conflicts/it';
import { createDates } from './dates';
import { errorsIt } from './errors/it';
import { logIt } from './log/it';
import type { Messages } from './messages';
import { remotesIt } from './remotes/it';
import { requestsIt } from './requests/it';
import { sendingIt } from './sending/it';

const integers = new Intl.NumberFormat('it');

export const it: Messages = {
  tagline: 'Client Git leggero',
  connecting: 'Collegamento in corso…',
  signedOut: {
    title: 'Serve un nuovo link di accesso',
    instructions: (command) =>
      `Esegui ${command} nel terminale: apre questa pagina con un link valido una sola volta.`,
  },
  git: {
    version: (version) => `Git ${version}`,
    danger: {
      opening: (version) =>
        `Con Git ${version} può bastare aprire un repository preparato da altri per eseguire codice scelto da chi lo ha preparato. Aggiorna Git prima di aprire repository di cui non ti fidi.`,
      cloning: (version) =>
        `Git ${version} ha falle note nel clone di repository malevoli. Aggiornalo: dalla versione 2.56.1 sono corrette.`,
    },
  },
  open: {
    label: 'Cartella del repository',
    placeholder: 'Percorso completo della cartella',
    submit: 'Apri',
    chooseFolder: 'Scegli cartella…',
    opening: 'Apertura in corso…',
  },
  recent: {
    title: 'Aperti di recente',
    forget: 'Togli dall’elenco',
  },
  hiddenCharacter:
    'Carattere che di solito non si vede: può nascondere ciò che il testo dice davvero.',
  crash: {
    title: 'Questa schermata non si può mostrare',
    explanation:
      'Talea si è fermato su qualcosa che non si aspettava. I tuoi file non sono stati toccati.',
    restart: 'Ricomincia',
  },
  trust: {
    sleepingFilters:
      'Alcuni file passano da un filtro, cioè da un programma che Git avvia per convertirli. Resta spento finché non ti fidi di questo repository, e nel frattempo i file possono sembrare modificati anche se non lo sono.',
    onlyYourPrograms:
      'Se ti fidi, Git avvierà solo programmi già configurati su questo PC: il repository non ne ha scelti altri.',
    trust: 'Mi fido di questo repository',
    trusted: 'Ti fidi di questo repository: i suoi programmi possono partire.',
    distrust: 'Non fidarti più',
  },
  toolbar: {
    toggleReferences: 'Mostra o nascondi i riferimenti',
    openAnother: 'Apri un altro repository',
    goToHead: 'Vai al commit su cui lavori',
    refresh: 'Aggiorna',
  },
  settings: {
    title: 'Impostazioni',
    language: 'Lingua',
    appearance: 'Aspetto',
    appearances: { system: 'Come il sistema', light: 'Chiaro', dark: 'Scuro' },
    close: 'Chiudi',
  },
  head: {
    detached: (commit) => `Commit ${commit}, senza branch`,
    unborn: (branch) => `${branch}, ancora senza commit`,
  },
  graph: {
    title: 'Storia dei commit',
    columns: {
      references: 'Branch e tag',
      graph: 'Grafo',
      message: 'Messaggio',
      author: 'Autore',
      date: 'Data',
    },
    labelKinds: { local: 'Branch', remote: 'Branch remoto', tag: 'Tag' },
    changes: (files) =>
      files === 0 ? 'Nessuna modifica locale' : `Modifiche locali: ${files} file`,
    noCommits: 'Questo repository non ha ancora commit.',
    noMatches: 'Nessun commit corrisponde alla ricerca.',
  },
  references: {
    title: 'Riferimenti',
    find: 'Trova un branch o un tag',
    sections: {
      branches: 'Branch locali',
      remotes: 'Remoti',
      workTrees: 'Worktree',
      stashes: 'Stash',
      tags: 'Tag',
    },
    found: (found, total) => `${found} di ${total}`,
    isolate: 'Mostra solo questo branch',
    showAll: 'Mostra di nuovo tutti i branch',
    hide: 'Nascondi dal grafo',
    show: 'Mostra di nuovo nel grafo',
    distance: (ahead, behind) =>
      `Rispetto al branch remoto: ${ahead} commit avanti, ${behind} indietro`,
  },
  search: {
    label: 'Cerca nella storia',
    placeholder: 'Cerca per messaggio, autore o SHA',
    filters: 'Filtri',
    author: 'Autore',
    anyAuthor: 'Tutti',
    period: 'Periodo',
    anyPeriod: 'Da sempre',
    lastDays: (days) => (days === 365 ? 'Ultimo anno' : `Ultimi ${days} giorni`),
    path: 'File o cartella',
    searching: 'Ricerca in corso…',
    matches: (count) =>
      count === 0
        ? 'Nessun commit trovato'
        : count === 1
          ? '1 commit trovato'
          : `${integers.format(count)} commit trovati`,
    previous: 'Risultato precedente',
    next: 'Risultato successivo',
    display: 'Come mostrare i risultati',
    highlight: 'Evidenzia',
    onlyMatches: 'Mostra solo questi',
    only: (branch) => `Solo ${branch}`,
    hiddenBranches: (count) =>
      count === 1 ? '1 branch nascosto' : `${integers.format(count)} branch nascosti`,
    clear: 'Azzera ricerca',
  },
  details: {
    title: 'Dettaglio',
    loading: 'Lettura in corso…',
    author: 'Autore',
    committer: 'Registrato da',
    date: 'Data',
    copyId: 'Copia lo SHA completo',
    copied: 'SHA copiato',
    copyFailed: 'Non è stato possibile copiare lo SHA',
    parents: (count) => (count > 1 ? 'Genitori' : 'Genitore'),
    noParents: 'Nessuno, è il primo commit',
    stashedOn: 'Creato su',
    changedFiles: (count) => (count === 1 ? 'File modificato' : 'File modificati'),
    noFiles: 'Questo commit non cambia nessun file.',
    localChanges: 'Modifiche locali',
    clean: 'Nessuna modifica: la cartella corrisponde all’ultimo commit.',
  },
  sections: {
    conflicted: 'In conflitto',
    staged: 'In stage',
    unstaged: 'Non in stage',
  },
  changes: {
    added: 'Aggiunto',
    modified: 'Modificato',
    deleted: 'Eliminato',
    type_changed: 'Tipo cambiato',
    renamed: 'Rinominato',
    copied: 'Copiato',
    untracked: 'Nuovo',
  },
  conflicts: {
    both_modified: 'Modificato da entrambi',
    both_added: 'Aggiunto da entrambi',
    both_deleted: 'Eliminato da entrambi',
    added_by_us: 'Aggiunto da noi',
    added_by_them: 'Aggiunto da loro',
    deleted_by_us: 'Eliminato da noi',
    deleted_by_them: 'Eliminato da loro',
  },
  renamedFrom: (path) => `da ${path}`,
  changing: changingIt,
  log: logIt,
  accounts: accountsIt,
  remotes: remotesIt,
  requests: requestsIt,
  cloning: cloningIt,
  closing: {
    title: 'Chiudere Talea?',
    explanation:
      'In un conflitto hai scelto o scritto qualcosa che non hai salvato. Chiudendo si perde.',
    yes: 'Chiudi',
    no: 'Torna a Talea',
  },
  conflictEditor: conflictsIt,
  sending: sendingIt,
  difference: {
    title: 'Differenze',
    back: 'Torna al grafo',
    fileHistory: 'Storia del file',
    fileHistoryHint: 'Mostra solo i commit che hanno cambiato questo file',
    display: 'Come mostrare le differenze',
    unified: 'Unificato',
    sideBySide: 'Affiancato',
    loading: 'Lettura delle differenze…',
    binary: 'File binario: non ci sono righe da confrontare.',
    tooLarge: 'File troppo grande per mostrarne le differenze.',
    sameContent: 'Il contenuto non cambia: sono diversi solo il nome o i permessi.',
    sameAsLast: 'Per ora il file è uguale a quello dell’ultimo commit.',
    expand: (lines) =>
      lines === 1 ? 'Mostra 1 riga uguale' : `Mostra ${integers.format(lines)} righe uguali`,
    noFinalNewline: 'Manca l’a capo alla fine del file',
  },
  footer: {
    reading: (commits) => `Lettura della storia: ${commits} commit`,
    commits: (commits) => `${commits} commit`,
    move: 'scorri',
    open: 'apri il primo file',
    back: 'torna indietro',
    search: 'cerca',
    nextClash: 'scontro successivo',
    save: 'salva',
  },
  failures: {
    unreachable: 'Il servizio di Talea non risponde. Controlla che sia avviato e riprova.',
    unexpected_answer:
      'La risposta del servizio non è quella attesa. Se Talea è stato aggiornato, ricarica la pagina.',
  },
  errors: errorsIt,
  technicalDetails: 'Dettagli tecnici',
  requestId: (id) => `Richiesta ${id}`,
  dates: createDates('it', { today: 'oggi', yesterday: 'ieri' }),
  number: integers.format,
  bytes: createBytes('it'),
};
