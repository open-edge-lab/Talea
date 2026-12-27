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
    nothingChanged: 'Non è cambiato nulla.',
    interrupted: 'Interrotto: non è cambiato nulla.',
    retry: 'Riprova',
    pulled: (from, commits) =>
      `${commits === 1 ? 'Un commit ricevuto' : `${commits} commit ricevuti`} da ${from}`,
    withdrawn: (commits) =>
      commits === 1
        ? 'Quello che nel remoto non c’è più è uscito anche dal tuo branch.'
        : 'Quelli che nel remoto non ci sono più sono usciti anche dal tuo branch.',
    upToDate: 'Hai già tutto ciò che c’è nel remoto',
    pulledElsewhere:
      'Nel frattempo sei passato a un altro branch: ho scaricato i commit nuovi, senza unirli.',
    pullAbandoned: 'Pull annullato: branch e file sono tornati com’erano',
    automatic: (isOn) =>
      isOn === true
        ? 'Talea controlla il remoto ogni 5 minuti, finché la guardi'
        : 'Il remoto si controlla solo quando lo chiedi',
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
