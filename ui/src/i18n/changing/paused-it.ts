import type { PausedMessages } from './paused-messages';

/** Una serie, iniziata dal terminale, prosegue con gli altri commit. */
function others(remaining: number): string {
  if (remaining === 0) {
    return '';
  }
  return remaining === 1 ? ', ne resta un altro' : `, ne restano altri ${remaining}`;
}

export const pausedIt: PausedMessages = {
  title: (paused) => {
    switch (paused.kind) {
      case 'merge':
        return 'Unione in pausa.';
      case 'rebase':
        return `Rebase in pausa, commit ${paused.step} di ${paused.total}.`;
      case 'cherry_pick':
        return `Copia di un commit in pausa${others(paused.remaining)}.`;
      case 'revert':
        return `Commit contrario in pausa${others(paused.remaining)}.`;
      case 'apply_patches':
        return 'Applicazione di patch in pausa.';
      case 'work_return':
        return 'Pull riuscito.';
    }
  },
  heading: (paused, { ours, theirs }) => {
    switch (paused) {
      case 'merge':
      case 'cherry_pick':
        return `${theirs} in ${ours}`;
      case 'rebase':
        return `${theirs} da ${ours}`;
      case 'revert':
      case 'apply_patches':
        return null;
      case 'work_return':
        return 'Le tue modifiche e quelle arrivate';
    }
  },
  conflicts: 'Le modifiche riprese sono in conflitto.',
  left: (count) => {
    if (count === 0) {
      return 'I conflitti sono risolti.';
    }
    return count === 1 ? 'Resta un file in conflitto.' : `Restano ${count} file in conflitto.`;
  },
  continue: {
    merge: 'Completa l’unione',
    rebase: 'Continua il rebase',
    cherry_pick: 'Completa la copia',
    revert: 'Crea il commit',
    apply_patches: 'Continua',
    work_return: 'Fatto',
  },
  abandon: {
    merge: 'Abbandona l’unione',
    rebase: 'Abbandona il rebase',
    cherry_pick: 'Abbandona la copia',
    revert: 'Abbandona',
    apply_patches: 'Abbandona',
    work_return: 'Annulla il pull',
  },
  skip: 'Salta questo commit',
  running: 'In corso…',
  hint: 'Apri un file per scegliere riga per riga, o tieni qui una delle due versioni. Dove non ci sono conflitti è già tutto a posto, e resta così.',
  list: 'In conflitto',
  toResolve: (count) => `${count} da risolvere`,
  allResolved: 'risolti',
  unsavedDraft: 'Bozza non salvata',
  about: {
    both_modified: () => 'cambiato da entrambi',
    both_added: () => 'aggiunto da entrambi',
    both_deleted: () => 'eliminato da entrambi, o rinominato in due modi diversi',
    added_by_us: ({ ours }) => `aggiunto in ${ours}`,
    added_by_them: ({ theirs }) => `aggiunto in ${theirs}`,
    deleted_by_us: ({ ours }) => `eliminato in ${ours}`,
    deleted_by_them: ({ theirs }) => `eliminato in ${theirs}`,
  },
  resolution: (resolution, sides) =>
    resolution === 'edited' ? 'risolto a mano' : `versione di ${sides[resolution]}`,
  keep: 'Tieni',
  keepVersion: (side) => `Tieni la versione di ${side}`,
  edit: 'Nell’editor…',
  resolve: 'Segna come risolto',
  sides: {
    stash: 'stash',
    opposite: 'commit contrario',
    patch: 'patch',
    commit: 'commit in arrivo',
    mine: 'le tue',
    arrived: 'quelle arrivate',
  },
  workWaiting: 'Le modifiche che non avevi in un commit aspettano da parte, e tornano alla fine.',
  workReturn: {
    left: (count) => {
      if (count === 0) {
        return 'Hai scelto come unire le tue modifiche.';
      }
      return count === 1
        ? 'Un file che stavi modificando è cambiato anche nel remoto, nelle stesse righe.'
        : `${count} file che stavi modificando sono cambiati anche nel remoto, nelle stesse righe.`;
    },
    about: {
      both_modified: 'cambiato da te e nel remoto',
      both_added: 'aggiunto da te e nel remoto',
      both_deleted: 'eliminato da te e nel remoto, o rinominato in due modi diversi',
      added_by_us: 'aggiunto nel remoto',
      added_by_them: 'aggiunto da te',
      deleted_by_us: 'eliminato nel remoto',
      deleted_by_them: 'eliminato da te',
    },
    resolution: {
      ours: 'tenute quelle arrivate',
      theirs: 'tenute le tue',
      edited: 'risolto a mano',
    },
    keepVersion: {
      ours: 'Tieni le modifiche arrivate',
      theirs: 'Tieni le tue modifiche',
    },
  },
  leftBehind: {
    explanation:
      'Talea aveva messo da parte le tue modifiche locali e non le ha ancora rimesse al loro posto. Sono al sicuro in uno stash.',
    takeBack: 'Riprendile',
    leave: 'Lasciale nello stash',
  },
};
