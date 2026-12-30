import type { RemoteMessages } from './messages';

export const remotesIt: RemoteMessages = {
  receive: {
    button: 'Pull',
    hint: 'Chiede al remoto se c’è qualcosa di nuovo e lo unisce',
    behind: (count) => `${count} commit da ricevere`,
    more: 'Altri modi di ricevere',
    merge: 'Ricevi e unisci',
    rebase: 'Ricevi e metti i tuoi commit dopo',
    fetch: 'Scarica senza unire',
    stopAutomatic: 'Smetti di controllare ogni 5 minuti',
    startAutomatic: 'Controlla da solo ogni 5 minuti',
  },
  interrupt: 'Interrompi',
  receiving: {
    preparing: 'Chiedo',
    moving: 'Scarico',
    assembling: 'Ricompongo',
    writing_files: 'Scrivo i file',
    joining: 'Unisco',
  },
  notices: {
    fetched: 'Scaricato: branch e file non sono cambiati.',
    interrupted: 'Interrotto: non è cambiato nulla.',
    retry: 'Riprova',
    pulled: (from, commits) =>
      `${commits === 1 ? 'Un commit ricevuto' : `${commits} commit ricevuti`} da ${from}`,
    withdrawn: (commits) =>
      commits === 1
        ? 'Quello che nel remoto non c’è più è uscito anche dal tuo branch.'
        : 'Quelli che nel remoto non ci sono più sono usciti anche dal tuo branch.',
    notWritten: (branches) =>
      branches === 1
        ? 'Un branch non è aggiornato: il perché è accanto al remoto.'
        : `${branches} branch non sono aggiornati: il perché è accanto al remoto.`,
    upToDate: 'Il tuo branch ha già tutto ciò che c’è nel remoto',
    othersMissing:
      'Gli altri branch e i tag non sono arrivati: per averli usa “Scarica senza unire”.',
    pulledElsewhere:
      'Nel frattempo sei passato a un altro branch: ho scaricato i commit nuovi, senza unirli.',
    pullAbandoned: 'Pull annullato: branch e file sono tornati com’erano',
    automatic: (isOn) =>
      isOn === true
        ? 'Talea controlla il remoto ogni 5 minuti, finché la guardi'
        : 'Il remoto si controlla solo quando lo chiedi',
  },
  settings: {
    no: 'Non ora',
    nothingYet: 'niente ancora',
    leftOut: (count) => (count === 1 ? '1 non scaricato' : `${count} non scaricati`),
    othersLeftOut: (count) => `E altri ${count}.`,
    whyLeftOut: ({ name, isTag, why }) => {
      const subject = isTag === true ? `Il tag “${name}”` : `“${name}”`;
      switch (why.kind) {
        case 'not_allowed':
          return `${subject} non si scarica: su questo computer un file non si può chiamare così.`;
        case 'too_long':
          return `${subject} non si scarica: su questo computer il percorso del suo file sarebbe troppo lungo.`;
        case 'not_written':
          return `${subject} non è aggiornato: il suo file non si può scrivere. Forse lo tiene occupato un altro programma. Talea ci riprova la prossima volta.`;
        case 'same_file':
          return `${subject} non si scarica: su questo computer si confonde con “${why.other}”. Per vederli tutti e due, uno va rinominato nel remoto.`;
        case 'in_place_of':
          return `${subject} non si scarica: su questo computer si confonde con “${why.followed}”, che un tuo branch segue e che nel remoto non c’è più.`;
      }
    },
    gone: 'Questo remoto non c’è più: ne restano i branch',
    addRemote: {
      title: 'Aggiungi un remoto',
      name: 'Nome',
      yes: 'Aggiungi e scarica',
    },
    renameRemote: {
      title: (name) => `Rinomina il remoto ${name}`,
      name: 'Nuovo nome',
      yes: 'Rinomina',
    },
    address: {
      menu: 'Cambia indirizzo…',
      title: (name) => `Indirizzo di ${name}`,
      explanation: 'Da lì ricevi, e lì invii. Dove si trovava prima non cambia nulla.',
      onlyReceives: (others) => `Da lì ricevi. Continui a inviare a ${others}.`,
      alsoSends: (others) => `Da lì ricevi, e lì invii. Continui a inviare anche a ${others}.`,
      hidden:
        'Quello di prima conteneva una password: qui non la mostro. Se serve ancora, scrivila.',
      label: 'Indirizzo',
      example: 'https://github.com/team/progetto.git',
      hint: 'Va bene anche git@github.com:team/progetto.git, o una cartella di questo PC.',
      problems: {
        empty: 'Scrivi l’indirizzo.',
        invalid: 'Questo non è l’indirizzo di un repository.',
      },
      yes: 'Cambia',
    },
    removeRemote: {
      menu: 'Rimuovi…',
      title: (name) => `Rimuovere ${name} da questo repository?`,
      explanation:
        'Lì non cambia nulla. Da qui spariscono i suoi branch, e i tuoi smettono di seguirli.',
      yes: 'Rimuovi',
    },
    follow: {
      menu: 'Scegli che cosa segue…',
      title: (branch) => `Che cosa segue ${branch}?`,
      explanation: 'Da quel branch riceve i commit nuovi, e lì invia i tuoi.',
      branch: 'Branch remoto',
      nothing: 'Nessuno',
      yes: 'Segui',
    },
  },
  questions: {
    rewritten: {
      title: 'La storia del branch remoto è stata riscritta',
      withdrawn: (commits) =>
        commits === 1
          ? 'Questo commit, che avevi già ricevuto, nel remoto non c’è più:'
          : 'Questi commit, che avevi già ricevuto, nel remoto non ci sono più:',
      hint: (own) =>
        own === 0
          ? 'Togliendoli anche qui il tuo branch torna uguale a quello remoto. Unendo, invece, resterebbero.'
          : 'Mettendo i tuoi commit dopo quelli nuovi, quelli tolti non ritornano. Unendo, invece, tornerebbero.',
      merge: 'Unisci comunque',
      yes: (own) => (own === 0 ? 'Toglili anche qui' : 'Metti i miei dopo i nuovi'),
      no: 'Non ora',
    },
    account: {
      title: (server) => `${server} ti chiede di farti riconoscere`,
      user: 'Nome utente',
      as: (user) => `Ti colleghi come ${user}.`,
      password: 'Password o token personale',
      keep: 'Ricorda nel portachiavi del PC',
      keepUntilClosed: 'Ricorda finché Talea resta aperta',
      hint: 'Talea la passa a Git: non finisce mai nel log, in un indirizzo o in un file.',
      exposed:
        'La connessione non è cifrata: chiunque sia sulla stessa rete potrebbe leggere la password.',
      yes: 'Accedi',
      no: 'Non ora',
    },
    passphrase: {
      title: 'La tua chiave SSH è protetta',
      explanation: (key) => `Serve la passphrase di ${key}.`,
      label: 'Passphrase',
      hint: 'Per non scriverla ogni volta, aggiungi la chiave all’agente SSH.',
      yes: 'Usa la chiave',
      no: 'Non ora',
    },
    unknownServer: {
      title: (server) => `È la prima volta che ti colleghi a ${server}`,
      explanation:
        'Confronta la sua impronta con quella che il servizio pubblica nelle sue pagine:',
      hint: 'Se è diversa, qualcuno potrebbe essersi messo in mezzo: non collegarti.',
      yes: 'È uguale, collegati',
      no: 'Non collegarti',
    },
    other: {
      title: 'SSH chiede qualcosa',
      hint: 'Queste parole può averle scritte il server a cui ti colleghi: rispondi solo se te le aspettavi.',
      label: 'Risposta',
      yes: 'Rispondi',
      no: 'Non ora',
    },
  },
};
