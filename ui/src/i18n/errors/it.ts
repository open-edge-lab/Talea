import type { ErrorMessages } from './messages';

export const errorsIt: ErrorMessages = {
  git_not_found: 'Git non è installato o non è stato trovato. Installalo e riprova.',
  git_version_unsupported: 'La versione di Git è troppo vecchia. Aggiornala e riprova.',
  git_command_failed: 'Git ha segnalato un errore.',
  git_timed_out: 'Git ha impiegato troppo tempo ed è stato fermato.',
  git_output_invalid: 'Git ha restituito una risposta che Talea non sa leggere.',
  path_not_found: 'La cartella non esiste o il percorso non è completo.',
  repository_not_found: 'In questa cartella non c’è un repository Git.',
  repository_not_open: 'Il repository non è più aperto. Aprilo di nuovo.',
  repository_not_trusted: 'La cartella appartiene a un altro utente e Git non la considera sicura.',
  repository_outside_allowed_roots:
    'La cartella è fuori da quelle permesse. Riavvia talea serve indicandola con --root.',
  repository_without_work_tree: 'Questo repository non ha una cartella di lavoro.',
  work_tree_elsewhere:
    'Questo repository dichiara che i suoi file sono in un’altra cartella (core.worktree). Talea non lo apre, perché potrebbe modificare file che non c’entrano.',
  git_folder_exposed:
    'In questo repository i dati di Git si raggiungono anche con un nome diverso da «.git», che un file del progetto può avere. Basterebbe cambiare branch per far partire un programma che nessuno ha visto: Talea non lo apre. Se lo hai ricevuto da qualcuno, clonalo di nuovo.',
  remote_branches_elsewhere:
    'In questo repository qualcosa fra i branch remoti porta ad altri riferimenti, e collegandosi cambierebbero anche i tuoi branch. Non ho fatto nulla. Se lo hai ricevuto da qualcuno, clonalo di nuovo.',
  remotes_overlap:
    'Due remoti tengono i loro branch nello stesso posto, come «team» e «team/fork», e non si capirebbe di chi sono. Non ho fatto nulla. Cambia nome a uno dei due, poi riprova.',
  repository_not_watchable:
    'Non è possibile accorgersi da soli delle novità in questa cartella: usa Aggiorna.',
  repository_busy:
    'Un altro programma sta usando il repository. Se nessuno lo sta usando, un comando di Git si è interrotto e ha lasciato il file index.lock.',
  files_changed: 'Nel frattempo i file sono cambiati, quindi non ho modificato nulla. Riprova.',
  programs_not_trusted:
    'Questo repository avvia dei suoi programmi, e non hai ancora detto di fidarti.',
  programs_changed:
    'Nel frattempo il repository ha cambiato i suoi programmi. Rileggili qui sopra prima di decidere.',
  settings_would_change:
    'Questo repository tiene delle impostazioni di git fra i suoi file, e l’operazione le cambierebbe a metà del lavoro, prima che tu possa vederle. Se sono modifiche tue, registrale con un commit e riprova; altrimenti eseguila dal terminale.',
  change_interrupted: 'Operazione interrotta.',
  file_not_writable:
    'Non riesco a modificare un file. Forse è aperto in un altro programma, oppure non hai il permesso di scriverlo.',
  file_obstructed:
    'Al posto di un file da ripristinare c’è una cartella, o viceversa. Spostala o eliminala, poi riprova.',
  lines_not_selectable:
    'Di questo file non si possono scegliere le singole righe, perché Git lo converte o non è fatto di righe. Usa il file intero.',
  identity_unknown: 'Per creare un commit servono il tuo nome e la tua email.',
  signing_failed:
    'Il commit non è stato firmato, quindi non è stato creato. Controlla la firma nella configurazione di Git.',
  name_taken: 'Questo nome esiste già, oppure un altro nome non gli lascia posto.',
  name_not_allowed:
    'Su questo computer un branch o un tag non può chiamarsi così. Scegli un altro nome.',
  branch_in_use: 'Questo branch è aperto in una cartella di lavoro.',
  files_in_the_way:
    'Alcuni file ignorati da Git verrebbero sovrascritti, quindi non ho cambiato nulla. Spostali e riprova.',
  hidden_changes_in_the_way:
    'Verrebbero sovrascritti dei file di cui hai nascosto le modifiche a Git (skip-worktree o assume-unchanged), quindi non ho cambiato nulla. Copiali altrove o mostrali di nuovo a Git, poi riprova.',
  local_changes_stashed:
    'L’operazione non è riuscita, e le modifiche locali che aveva messo da parte non potevano tornare al loro posto: le trovi in Stash, intere.',
  local_changes_trashed:
    'Nel frattempo qualcuno ha salvato dei file o creato un commit, quindi mi sono fermata. Quello che c’è adesso resta; le modifiche di prima che non potevano tornare al loro posto le trovi nel cestino, o accanto ai file se il cestino non le accetta.',
  folder_not_empty: 'La cartella esiste già e non è vuota.',
  work_tree_has_changes: 'La cartella contiene modifiche che non sono in nessun commit.',
  operation_paused: 'C’è un’operazione in pausa: completala o abbandonala prima di continuare.',
  nothing_to_undo: 'Non c’è nulla da annullare.',
  editor_unknown: 'Non so con quale editor aprire il file.',
  editor_not_started: 'L’editor non si è aperto. Controlla quello scelto in Git (core.editor).',
  nothing_paused: 'Non c’è nessuna operazione in pausa.',
  conflicts_left: 'Restano dei file in conflitto: scegli prima una versione per ognuno.',
  conflict_markers_left:
    'Nel file ci sono ancora i segni con cui Git mostra le due versioni (<<<<<<< e >>>>>>>). Toglili e riprova.',
  character_not_allowed:
    'Questo file non è in UTF-8, e uno dei caratteri che hai scritto nella sua codifica non esiste. Sostituiscilo e riprova.',
  merge_not_started:
    'Questa unione non contiene nulla dell’altro branch: concludendola ne scarteresti le modifiche. Abbandonala e riprova o, se è proprio ciò che vuoi, concludila dal terminale.',
  operation_half_abandoned:
    'Talea si è chiusa mentre abbandonavi questa operazione, e una parte dei suoi file non c’è già più: concludendola andrebbero persi. Abbandonala di nuovo. Ciò che hai scritto resta.',
  cannot_fast_forward:
    'I due branch sono andati avanti ognuno per conto suo: serve un’unione o un rebase.',
  no_commits: 'Il branch corrente non ha ancora commit.',
  nothing_to_stash: 'Non ci sono modifiche da mettere da parte.',
  undo_blocked:
    'Per tornare indietro si perderebbero delle modifiche locali. Registrale in un commit, mettile da parte o sposta i file altrove, poi riprova.',
  undo_not_possible:
    'Non posso annullare: dopo quella modifica il repository è cambiato, e rischierei di perdere lavoro.',
  not_on_branch:
    'Sei su un commit senza branch: per ricevere e inviare serve un branch. Passa a uno, o creane uno qui.',
  no_upstream: 'Questo branch non è ancora nel remoto: non c’è nulla da ricevere.',
  remote_branch_missing:
    'Il branch che ricevi non è più nel remoto: qualcuno può averlo eliminato, o rinominato.',
  branches_confused:
    'Nel remoto c’è un altro branch che questo computer confonde con quello che segui: di solito cambiano solo le maiuscole. Rinominane uno nel remoto, poi riprova.',
  remote_unknown:
    'Questo repository non è collegato a un remoto, oppure quello indicato non c’è più.',
  remote_unreachable: 'Il server non risponde, oppure la connessione è caduta.',
  remote_not_found:
    'Il server non trova questo repository. Controlla l’indirizzo del remoto, e se hai il permesso di vederlo.',
  access_denied:
    'Il server non ti riconosce, o non hai il permesso. Controlla nome utente, password e chiave SSH.',
  server_not_trusted:
    'Non posso verificare l’identità del server: il suo certificato, o la sua chiave SSH, non è quello atteso.',
  service_unreachable: 'Il servizio non risponde, oppure la connessione è caduta.',
  service_answer_invalid:
    'Il servizio ha risposto in un modo che Talea non capisce. Se la tua rete chiede di accedere, apri una pagina nel browser e riprova.',
  service_refused: 'Il servizio non ha voluto farlo: il motivo è nei dettagli.',
  sign_in_not_available:
    'In questa versione di Talea l’accesso con un codice non è disponibile per questo servizio. Puoi collegarti con un token personale.',
  account_not_connected:
    'Non c’è un account collegato per questo server. Puoi collegarlo dal pulsante in alto a destra.',
  account_not_accepted:
    'Il servizio non accetta più questo account: il permesso è scaduto, o è stato tolto. Collegalo di nuovo.',
  account_not_allowed: 'Con questo account non hai il permesso di farlo.',
  keychain_unavailable:
    'Il portachiavi del computer non risponde, e il permesso è ancora lì dentro. Sbloccalo e riprova.',
  organization_not_approved:
    'L’organizzazione non ha ancora approvato Talea. Può farlo chi la gestisce, su GitHub. Oppure puoi collegarti con un token personale.',
  project_not_found: 'Il progetto non c’è, o con questo account non puoi vederlo.',
  change_request_changed: 'Nel frattempo sono arrivati altri commit: guardali, poi riprova.',
  change_request_not_mergeable:
    'Per ora il servizio non permette di unirla: il motivo è nei dettagli.',
  too_many_requests: 'Troppe richieste in poco tempo. Riprova fra qualche minuto.',
  browser_not_opened: 'Non riesco ad aprire il browser.',
  settings_not_saved: 'Talea non è riuscito a salvare le proprie impostazioni.',
  operation_unknown: 'Questa funzione non è disponibile nella versione in uso.',
  operation_input_invalid: 'La richiesta non è valida.',
  session_required: 'L’accesso è scaduto.',
  login_code_invalid: 'Il link di accesso è scaduto o è già stato usato.',
  request_rejected: 'La richiesta è stata rifiutata per motivi di sicurezza.',
  internal: 'Si è verificato un errore interno. I dettagli sono nei log.',
};
