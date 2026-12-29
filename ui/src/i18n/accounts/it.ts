import type { AccountMessages } from './messages';

export const accountsIt: AccountMessages = {
  none: 'Nessun account collegato',
  title: 'Account collegati',
  connect: (service) => `Collega ${service}…`,
  connectAgain: 'Collega di nuovo…',
  withToken: 'Con un token personale…',
  disconnect: 'Scollega',
  disconnectFrom: (login, server) => `Scollega ${login} da ${server}`,
  forgotten: (service) =>
    `Talea lo ha dimenticato. Su ${service} il permesso vale finché non lo togli.`,
  permissions: (service) => `Apri i permessi su ${service}`,
  states: {
    until_closed:
      'Vale finché Talea resta aperta: questo computer non ha un portachiavi in cui tenerlo.',
    not_accepted: 'Il servizio non lo accetta più.',
  },
  signIn: {
    title: (service) => `Collega ${service}`,
    instructions: 'Scrivi questo codice nella pagina che si apre, e conferma lì.',
    code: 'Codice da scrivere',
    asking: (service) => `Chiedo un codice a ${service}…`,
    waiting: 'Aspetto che tu scriva il codice',
    confirming: (service) => `Aspetto la conferma da ${service}`,
    privacy: (service) =>
      `Talea non vede mai la tua password. Riceve un permesso, che tiene nel portachiavi del computer e che puoi togliere quando vuoi su ${service}.`,
    open: (service) => `Copia il codice e apri ${service}`,
    copyFailed: 'Non riesco a copiarlo: scrivilo a mano.',
    no: 'Non ora',
    refused: (service) => `Su ${service} hai scelto di non dare il permesso.`,
    expired: 'Il codice non vale più: è passato troppo tempo.',
    again: 'Chiedi un altro codice',
  },
  token: {
    title: 'Collega con un token personale',
    explanation:
      'Per un server GitLab aziendale, o per i progetti di un’organizzazione che su GitHub non ha approvato Talea.',
    server: 'Indirizzo',
    serverExample: 'https://gitlab.example.com',
    token: 'Token personale',
    hint: 'Si crea sul sito, fra le impostazioni del tuo profilo. Permessi: api e write_repository su GitLab; repo, workflow e read:org su GitHub.',
    invalid: 'Scrivi l’indirizzo di un server, che inizi con https://.',
    yes: 'Collega',
    no: 'Non ora',
  },
};
