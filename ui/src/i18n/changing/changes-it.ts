import type { UndoLabel } from '../../generated/api';

/** Completa la frase "Annulla: …". */
export function nameOfChange(change: UndoLabel): string {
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
    case 'merged':
      return `unione di ${change.from}`;
    case 'fast_forwarded':
      return `avanzamento a ${change.to}`;
    case 'pulled':
      return `pull da ${change.from}`;
    case 'rebased':
      return `rebase su ${change.onto}`;
    case 'cherry_picked':
      return `copia di «${change.subject}»`;
    case 'reverted':
      return `commit contrario di «${change.subject}»`;
    case 'reset':
      return `ritorno a ${change.to}`;
    case 'remote_added':
      return `remoto ${change.name} aggiunto`;
    case 'remote_renamed':
      return `nuovo nome del remoto ${change.to}`;
    case 'remote_moved':
      return `nuovo indirizzo di ${change.name}`;
    case 'remote_removed':
      return `rimozione del remoto ${change.name}`;
    case 'followed':
      return `branch remoto che ${change.name} segue`;
    case 'conflict_resolved':
      return `scelta per ${change.path}`;
    case 'conflict_reopened':
      return `ripensamento su ${change.path}`;
  }
}

export function describeDone(change: UndoLabel): string {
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
    case 'merged':
      return `${change.from} unito`;
    case 'fast_forwarded':
      return `Il branch ora arriva dove si trova ${change.to}`;
    case 'pulled':
      return `Pull da ${change.from}`;
    case 'rebased':
      return `Il branch ora parte da ${change.onto}`;
    case 'cherry_picked':
      return 'Commit copiato';
    case 'reverted':
      return 'Creato un commit che toglie quelle modifiche';
    case 'reset':
      return `Il branch è tornato a ${change.to}`;
    case 'remote_added':
      return `Remoto ${change.name} aggiunto`;
    case 'remote_renamed':
      return `Ora il remoto si chiama ${change.to}`;
    case 'remote_moved':
      return `Indirizzo di ${change.name} cambiato`;
    case 'remote_removed':
      return `Remoto ${change.name} rimosso da questo repository`;
    case 'followed':
      return `Ho cambiato il branch remoto che ${change.name} segue`;
    case 'conflict_resolved':
      return `Conflitto risolto in ${change.path}`;
    case 'conflict_reopened':
      return `Di nuovo in conflitto: ${change.path}`;
  }
}
