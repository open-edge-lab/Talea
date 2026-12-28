import type { SendingMessages } from './messages';

export const sendingIt: SendingMessages = {
  button: 'Push',
  hints: {
    nothing: 'Niente da inviare',
    publish: 'Pubblica questo branch',
    ahead: (commits, to) => `${commits} commit da inviare a ${to}`,
    elsewhere: (remote) => `Invia a ${remote}, non da dove ricevi`,
  },
  more: 'Altri modi di inviare',
  push: 'Invia i tuoi commit',
  withTags: 'Invia anche i tag',
  overwrite: 'Sovrascrivi il branch remoto…',
  progress: {
    preparing: 'Preparo',
    moving: 'Invio',
    assembling: 'Concludo',
    writing_files: 'Concludo',
    joining: 'Concludo',
  },
  menus: {
    deleteBranch: (remote) => `Elimina da ${remote}…`,
    tag: 'Invia al remoto',
    deleteTag: 'Elimina dal remoto…',
  },
  notices: {
    pushed: (commits, to) => {
      if (commits === null) {
        return `Pubblicato in ${to}`;
      }
      return commits === 1 ? `Un commit inviato a ${to}` : `${commits} commit inviati a ${to}`;
    },
    tags: (tags) => (tags === 1 ? 'E con loro un tag.' : `E con loro ${tags} tag.`),
    upToDate: 'Il remoto ha già tutto',
    interrupted: 'Interrotto: il remoto potrebbe aver già ricevuto i commit.',
    refusedByHook: 'Un hook ha fermato l’invio. Nel remoto non è cambiato nulla:',
    refusedInSilence:
      'Un hook ha fermato l’invio, senza dire perché. Nel remoto non è cambiato nulla.',
    refusedByServer: 'Il remoto non ha accettato:',
    tagPushed: (name, remote) => `Tag ${name} inviato a ${remote}`,
    tagUpToDate: (name, remote) => `${remote} ha già il tag ${name}`,
    tagTaken: (name, remote) =>
      `In ${remote} c’è già un tag ${name}, che porta a un altro commit. L’ho lasciato: altri possono averlo già scaricato.`,
    deleted: (name) => `${name} eliminato dal remoto`,
    alreadyGone: (name) => `${name} nel remoto non c’era già più`,
    changed: (name) =>
      `Nel remoto ${name} non è più quello che vedevi: non l’ho eliminato. Ricontrolla e riprova.`,
  },
  questions: {
    no: 'Non ora',
    publish: {
      title: (branch) => `Pubblica ${branch}`,
      first:
        'È la prima volta che lo invii. Da qui in poi Pull e Push useranno quel branch remoto.',
      otherName: (branch, followed) =>
        `${branch} riceve da ${followed}, che ha un altro nome. Per inviare lì i tuoi commit scrivi quel nome, altrimenti nasce un branch nuovo.`,
      remote: 'Remoto',
      name: 'Nome nel remoto',
      exists: 'C’è già: riceverà i commit che gli mancano.',
      yes: 'Pubblica',
    },
    destination: {
      title: 'Controlla dove invii',
      explanation: (remote, addresses) =>
        addresses === 1
          ? `Il repository è configurato per inviare a ${remote}, che si trova qui:`
          : `Il repository è configurato per inviare a ${remote}, cioè a tutti questi indirizzi:`,
      hint: 'Se non li riconosci non inviare: chi ha preparato il repository potrebbe ricevere il tuo lavoro.',
      yes: 'Sono giusti, invia',
      no: 'Non inviare',
    },
    pullFirst: {
      title: (commits) =>
        commits === 1
          ? 'Nel remoto c’è un commit che non hai'
          : `Nel remoto ci sono ${commits} commit che non hai`,
      hint: 'Non è stato inviato nulla. Prima vanno uniti ai tuoi.',
      yes: 'Pull, poi Push',
    },
    overwrite: {
      title: (to) => `Sovrascrivere ${to}?`,
      ownRewrite:
        'Hai riscritto dei commit già inviati: nel remoto ci sono ancora le versioni di prima.',
      nothingLost: 'Il branch remoto diventerà uguale al tuo.',
      lost: (commits) =>
        commits === 1
          ? 'Il branch remoto diventerà uguale al tuo e perderà questo commit:'
          : 'Il branch remoto diventerà uguale al tuo e perderà questi commit:',
      hint: 'Se nel frattempo qualcuno ha inviato altro, Talea si ferma. Non si può annullare: avvisa chi lavora sullo stesso branch.',
      merge: 'Unisci invece le due versioni',
      yes: 'Sovrascrivi il remoto',
      no: 'Lascia com’è',
    },
    deleteBranch: {
      title: (name, remote) => `Eliminare ${name} da ${remote}?`,
      explanation: 'Sparisce per tutti. Il tuo branch locale, se c’è, resta.',
      onlyThere: (commits) =>
        commits === 1
          ? 'Questo commit si trova solo lì:'
          : `Questi ${commits} commit si trovano solo lì:`,
      yes: 'Elimina dal remoto',
      no: 'Tienilo',
    },
    deleteTag: {
      title: (name) => `Eliminare il tag ${name} dal remoto?`,
      explanation: 'Chi l’ha già scaricato lo tiene. Il tuo resta.',
      yes: 'Elimina dal remoto',
      no: 'Tienilo',
    },
    andOthers: (commits) => (commits === 1 ? 'e un altro' : `e altri ${commits}`),
  },
};
