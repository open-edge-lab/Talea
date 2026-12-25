import type { Messages } from './messages';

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
    unsafeClone: (version) =>
      `Git ${version} ha una vulnerabilità critica nel clone di repository malevoli. Aggiornalo almeno alla versione 2.45.1.`,
  },
  open: {
    label: 'Cartella del repository',
    placeholder: 'Percorso completo della cartella',
    submit: 'Apri',
    chooseFolder: 'Scegli cartella…',
    opening: 'Apertura in corso…',
  },
  status: {
    refresh: 'Aggiorna',
    loading: 'Lettura dello stato…',
    clean: 'Nessuna modifica: la cartella corrisponde all’ultimo commit.',
    detached: (commit) => `Commit ${commit}, senza branch`,
    unborn: (branch) => `${branch}, ancora senza commit`,
    tracked: (upstream, ahead, behind) =>
      ahead === 0 && behind === 0
        ? `Allineato con ${upstream}`
        : `${upstream}: ${ahead} avanti, ${behind} indietro`,
    gone: (upstream) => `${upstream} non esiste più fra i branch remoti`,
    stashes: (count) => (count === 1 ? '1 stash' : `${count} stash`),
    renamedFrom: (path) => `da ${path}`,
    untrackedFile: 'Nuovo',
    bare: 'Repository senza cartella di lavoro: non ci sono file da mostrare.',
  },
  sections: {
    conflicted: 'In conflitto',
    staged: 'In stage',
    unstaged: 'Non in stage',
    untracked: 'Non tracciati',
  },
  changes: {
    added: 'Aggiunto',
    modified: 'Modificato',
    deleted: 'Eliminato',
    type_changed: 'Tipo cambiato',
    renamed: 'Rinominato',
    copied: 'Copiato',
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
  failures: {
    unreachable: 'Il servizio di Talea non risponde. Controlla che sia avviato e riprova.',
    unexpected_answer:
      'La risposta del servizio non è quella attesa. Se Talea è stato aggiornato, ricarica la pagina.',
  },
  errors: {
    git_not_found: 'Git non è installato o non è stato trovato. Installalo e riprova.',
    git_version_unsupported: 'La versione di Git è troppo vecchia. Aggiornala e riprova.',
    git_command_failed: 'Git ha segnalato un errore.',
    git_timed_out: 'Git ha impiegato troppo tempo ed è stato fermato.',
    git_output_invalid: 'Git ha restituito una risposta che Talea non sa leggere.',
    path_not_found: 'La cartella non esiste o il percorso non è completo.',
    repository_not_found: 'In questa cartella non c’è un repository Git.',
    repository_not_open: 'Il repository non è più aperto. Aprilo di nuovo.',
    repository_not_trusted:
      'La cartella appartiene a un altro utente e Git non la considera sicura.',
    repository_outside_allowed_roots:
      'La cartella è fuori da quelle permesse. Riavvia talea serve indicandola con --root.',
    repository_without_work_tree: 'Questo repository non ha una cartella di lavoro.',
    operation_unknown: 'Questa funzione non è disponibile nella versione in uso.',
    operation_input_invalid: 'La richiesta non è valida.',
    session_required: 'L’accesso è scaduto.',
    login_code_invalid: 'Il link di accesso è scaduto o è già stato usato.',
    request_rejected: 'La richiesta è stata rifiutata per motivi di sicurezza.',
    internal: 'Si è verificato un errore interno. I dettagli sono nei log.',
  },
  technicalDetails: 'Dettagli tecnici',
  requestId: (id) => `Richiesta ${id}`,
};
