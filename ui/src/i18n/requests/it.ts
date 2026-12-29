import { createDuration } from '../durations';
import type { RequestMessages } from './messages';

export const requestsIt: RequestMessages = {
  names: {
    github: { one: 'pull request', many: 'Pull request', checks: 'Controlli' },
    gitlab: { one: 'merge request', many: 'Merge request', checks: 'Pipeline' },
  },
  list: {
    toSeeThem: 'per vederle qui.',
    connect: (service) => `Collega ${service}`,
    none: 'Nessuna aperta.',
    more: (shown, total, service) =>
      `Sono le ${shown} più recenti di ${total}: le altre si vedono su ${service}.`,
    project: 'Progetto',
    draft: 'bozza',
    isWaitingForMe: 'Aspetta la tua revisione',
    titleAndAuthor: (title, author) => `${title}, di ${author}`,
    checks: (state) => `Controlli: ${state}`,
    retry: 'Riprova',
    create: (one) => `Crea una ${one}`,
  },
  someone: 'un account che non c’è più',
  checkStates: {
    none: 'nessuno',
    running: 'in corso',
    passed: 'riuscito',
    failed: 'non riuscito',
    skipped: 'saltato',
  },
  opinions: {
    awaited: 'non ha ancora risposto',
    approved: 'approva',
    changes_requested: 'chiede modifiche',
    commented: 'ha commentato',
  },
  ownOpinions: {
    awaited: 'non hai ancora risposto',
    approved: 'hai approvato',
    changes_requested: 'hai chiesto modifiche',
    commented: 'hai commentato',
  },
  obstacles: {
    draft: () => 'È una bozza: chi l’ha aperta deve prima dire che è pronta.',
    conflicts: () => 'È in conflitto con il branch in cui va unita.',
    checks_failed: () => 'Un controllo non è riuscito.',
    checks_running: () => 'I controlli non hanno ancora finito.',
    review_missing: () => 'Manca l’approvazione di chi la deve rivedere.',
    changes_requested: () => 'Un revisore ha chiesto delle modifiche.',
    discussions_open: () => 'Ci sono discussioni ancora aperte.',
    outdated: () =>
      'Prima deve ricevere ciò che è arrivato nel frattempo nel branch in cui va unita.',
    undecided: (service) => `${service} non sa ancora dire se si può unire.`,
    other_rule: () => 'Una regola del progetto non permette ancora di unirla.',
  },
  states: {
    merged: 'È già stata unita.',
    closed: 'È stata chiusa senza unirla.',
  },
  duration: createDuration('it'),
  detail: {
    open: (service) => `Apri su ${service}`,
    close: 'Chiudi',
    draft: 'bozza',
    into: 'verso',
    from: 'da',
    tryIt: 'Provala: passa al branch',
    isHere: 'Ci stai lavorando',
    hasMoved:
      'Nel frattempo è cambiata: ci sono altri commit, o va in un altro branch. Qui vedi ancora quella di prima.',
    showNewer: 'Mostra com’è adesso',
    ready: 'È pronta',
    merge: 'Unisci…',
    approve: 'Approva',
    askForChanges: 'Chiedi modifiche…',
    comment: 'Commenta…',
    you: 'Tu',
    reviews: 'Revisioni',
    noReviews: 'Nessuna, finora.',
    allChecks: (count) => `Mostra tutti e ${count}`,
    comments: (count, service) => {
      if (count === 0) {
        return 'Nessun commento.';
      }
      return count === 1
        ? `Un commento: si legge su ${service}.`
        : `${count} commenti: si leggono su ${service}.`;
    },
    readingFiles: 'Leggo che cosa cambia…',
  },
  questions: {
    no: 'Non ora',
    create: {
      title: (one) => `Nuova ${one}`,
      from: (branch, commits, project) => {
        const count = commits === 1 ? 'un commit' : `${commits} commit`;
        return commits === null
          ? `Da ${branch}, in ${project}.`
          : `Da ${branch}, ${count}, in ${project}.`;
      },
      sendsFirst: 'Se nel remoto manca qualcosa, prima lo invio.',
      into: 'Verso',
      name: 'Titolo',
      body: 'Descrizione',
      reviewers: 'Chiedi una revisione a',
      draft: 'È una bozza: non è ancora pronta da rivedere',
      yes: 'Crea',
    },
    review: {
      whatToChange: 'Che cosa va cambiato?',
      comment: 'Che cosa vuoi scrivere?',
      text: 'Commento',
      hint: (one, service) =>
        `Lo legge chiunque può vedere la ${one}. I commenti alle singole righe si scrivono ancora su ${service}.`,
      askForChanges: 'Chiedi modifiche',
      send: 'Commenta',
    },
    merge: {
      title: (branch, into) => `Unire ${branch} in ${into}?`,
      how: 'Come',
      ways: {
        usual: 'Come vuole il progetto',
        merge: 'Con un commit di unione: restano tutti i commit',
        squash: 'In un solo commit, con il titolo della richiesta',
        rebase: 'I commit uno dopo l’altro, senza unione',
      },
      deleteBranch: (branch, remote) => `Poi elimina ${branch} da ${remote}`,
      isDeletedBy: (service, branch) =>
        `Dopo averla unita, ${service} elimina ${branch}: lo vuole il progetto.`,
      branchStays: 'Il branch remoto resta: ci stai lavorando.',
      hint: (service) =>
        `L’unione avviene su ${service} e vale per tutti: da qui non si può annullare. I tuoi file e i tuoi branch locali non cambiano.`,
      yes: 'Unisci',
    },
  },
  notices: {
    created: (name, service) => `${name} creata su ${service}`,
    reviewersNotAsked: 'Però non sono riuscito a chiedere la revisione: fallo sul sito.',
    approved: (name) => `${name} approvata`,
    changesAsked: (name) => `${name}: hai chiesto delle modifiche`,
    commented: (name) => `${name}: commento inviato`,
    ready: (name) => `${name}: ora si può rivedere`,
    merged: (name, into) => `${name} unita in ${into}. Per averla qui, passa a ${into} e fai Pull`,
    branchKept: 'Il branch remoto è rimasto: nel frattempo è cambiato.',
    needsBranch: 'Sei su un commit senza branch: creane uno per proporlo',
    isUsualBranch: (branch, one) =>
      `Sei su ${branch}: passa al branch che vuoi proporre in una ${one}`,
  },
};
