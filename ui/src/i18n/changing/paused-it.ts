import type { PausedMessages } from './paused-messages';

export const pausedIt: PausedMessages = {
  title: (paused) => {
    switch (paused.kind) {
      case 'merge':
        return 'Unione in pausa.';
      case 'rebase':
        return `Rebase in pausa, commit ${paused.step} di ${paused.total}.`;
      case 'cherry_pick':
        return 'Copia di un commit in pausa.';
      case 'revert':
        return 'Commit contrario in pausa.';
      case 'apply_patches':
        return 'Applicazione di patch in pausa.';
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
  },
  abandon: {
    merge: 'Abbandona l’unione',
    rebase: 'Abbandona il rebase',
    cherry_pick: 'Abbandona la copia',
    revert: 'Abbandona',
    apply_patches: 'Abbandona',
  },
  skip: 'Salta questo commit',
  running: 'In corso…',
  hint: 'Scegli una versione per ogni file, oppure modificalo nel tuo editor. Le parti senza conflitti sono già a posto.',
  list: 'In conflitto',
  toResolve: (count) => `${count} da risolvere`,
  allResolved: 'risolti',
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
  },
};
