import type { RemoteMessages } from './messages';

export const remotesIt: RemoteMessages = {
  receive: {
    button: 'Fetch',
    hint: 'Chiede al remoto se c’è qualcosa di nuovo. Branch e file non cambiano',
    more: 'Altri modi di ricevere',
  },
  interrupt: 'Interrompi',
  receiving: {
    preparing: 'Chiedo',
    moving: 'Scarico',
    assembling: 'Ricompongo',
    writing_files: 'Scrivo i file',
  },
  notices: {
    fetched: 'Scaricato: branch e file non sono cambiati.',
    nothingChanged: 'Non è cambiato nulla.',
    interrupted: 'Interrotto: non è cambiato nulla.',
    retry: 'Riprova',
  },
  questions: {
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
