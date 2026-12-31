// File generato da `npm run generate`: non modificarlo a mano.
// Nasce dalle operazioni in crates/talea-app/src/operations.

/**
 * Com'è andato l'abbandono di un'operazione in pausa.
 */
export type Abandonment =
  | { readonly areChoicesStashed: boolean; readonly filesLeftBehind: ReadonlyArray<string>; readonly isBranchBack: boolean; readonly isWorkStashed: boolean; readonly keptInTrash: ReadonlyArray<string>; readonly kind: 'done'; readonly strayCommits: number }
  | { readonly files: ReadonlyArray<string>; readonly kind: 'blocked' };

export interface AccountAwaitInput {
  /**
   * Quello che l'utente ha visto.
   */
  readonly code: string;
}

export interface AccountConnectInput {
  readonly service: HostingService;
}

export interface AccountConnectWithTokenInput {
  readonly server: ServerAddress;
  readonly service: HostingService;
  readonly token: SecretText;
}

export interface AccountDisconnectInput {
  readonly server: ServerAddress;
}

export type AccountInterruptInput = Record<string, never>;

export type AccountListInput = Record<string, never>;

/**
 * Se un account collegato si può usare.
 */
export type AccountState =
  | 'valid'
  | 'until_closed'
  | 'not_accepted';

/**
 * Branch locale, o di un remoto.
 */
export type AnyBranch =
  | { readonly kind: 'local'; readonly name: ReferenceName }
  | { readonly kind: 'remote'; readonly name: ReferenceName; readonly remote: ReferenceName };

/**
 * Errore consegnato a un'interfaccia: sempre riconducibile a una richiesta nei log.
 */
export interface AppError {
  readonly code: ErrorCode;
  readonly detail: string;
  readonly requestId: RequestId;
}

export interface AppInfo {
  readonly git: GitInfo;
  readonly name: string;
  readonly version: string;
}

export type AppInfoInput = Record<string, never>;

export interface BranchColor {
  /**
   * Nome completo del branch, per esempio `refs/heads/main`.
   */
  readonly branch: string;
  /**
   * Stesso numero usato nelle righe della storia.
   */
  readonly color: number;
}

export interface BranchCreateInput {
  readonly name: ReferenceName;
  readonly repository: RepositoryId;
  readonly start: CommitId;
  /**
   * Se passare subito al nuovo branch, e che cosa fare delle modifiche locali. Assente se si resta dove
   * si è.
   */
  readonly switch?: LocalChanges | null;
}

export interface BranchDeleteInput {
  readonly name: ReferenceName;
  readonly repository: RepositoryId;
}

export interface BranchDeleteUnmergedInput {
  readonly name: ReferenceName;
  readonly repository: RepositoryId;
}

/**
 * Com'è andata l'eliminazione di un branch.
 */
export type BranchDeletion =
  | { readonly kind: 'deleted' }
  | { readonly commits: number; readonly kind: 'unmerged' };

/**
 * Distanza di un branch locale. I branch che non ne seguono uno esistente non compaiono.
 */
export interface BranchDistance {
  /**
   * Commit presenti solo nel branch.
   */
  readonly ahead: number;
  /**
   * Commit presenti solo in quello seguito.
   */
  readonly behind: number;
  readonly branch: string;
}

export interface BranchFollowInput {
  readonly followed?: AnyBranch | null;
  readonly name: ReferenceName;
  readonly repository: RepositoryId;
}

/**
 * Distanza fra il branch corrente e un altro.
 */
export interface BranchRelation {
  /**
   * Commit presenti solo in quello corrente.
   */
  readonly ahead: number;
  /**
   * Commit presenti solo nell'altro.
   */
  readonly behind: number;
}

export interface BranchRenameInput {
  readonly name: ReferenceName;
  readonly newName: ReferenceName;
  readonly repository: RepositoryId;
}

export interface BranchResetHardInput {
  readonly commit: CommitId;
  readonly repository: RepositoryId;
}

export interface BranchResetInput {
  readonly commit: CommitId;
  readonly repository: RepositoryId;
}

export interface BranchSwitchInput {
  /**
   * Che cosa fare se delle modifiche locali sono d'intralcio.
   */
  readonly localChanges: LocalChanges;
  readonly name: ReferenceName;
  readonly repository: RepositoryId;
}

export interface BranchTrackInput {
  /**
   * Che cosa fare se delle modifiche locali sono d'intralcio.
   */
  readonly localChanges: LocalChanges;
  /**
   * Nome del branch nel remoto, e di quello da creare.
   */
  readonly name: ReferenceName;
  readonly remote: ReferenceName;
  readonly repository: RepositoryId;
}

export type ChangeKind =
  | { readonly kind: 'added' }
  | { readonly kind: 'modified' }
  | { readonly kind: 'deleted' }
  | { readonly kind: 'type_changed' }
  | { readonly from: string; readonly kind: 'renamed' }
  | { readonly from: string; readonly kind: 'copied' };

/**
 * Com'è andata un'operazione che riscrive dei file di lavoro.
 */
export type ChangeOutcome =
  | { readonly isWorkStashed: boolean; readonly keptInTrash: ReadonlyArray<string>; readonly kind: 'done'; readonly strayCommits: number }
  | { readonly kind: 'unchanged' }
  | { readonly files: ReadonlyArray<string>; readonly kind: 'blocked' }
  | { readonly kind: 'conflicts' }
  | { readonly kind: 'paused' }
  | { readonly kind: 'refused'; readonly output: string };

/**
 * Tutto ciò che si mostra di una richiesta.
 */
export interface ChangeRequest {
  /**
   * Commit del branch in cui va unita con cui confrontarla: ciò che porta comincia dall'ultimo in comune.
   */
  readonly base: CommitId;
  readonly body: string;
  readonly checks: ReadonlyArray<Check>;
  readonly comments: number;
  /**
   * Vero se di solito il progetto elimina il branch dopo averlo unito.
   */
  readonly deletesBranch: boolean;
  /**
   * Vero se l'ha aperta chi guarda.
   */
  readonly isOwn: boolean;
  /**
   * Modi in cui chi guarda può unirla, dal consueto. Nessuno, se non ha il permesso.
   */
  readonly mergeWays: ReadonlyArray<MergeWay>;
  /**
   * Perché adesso il servizio non la unirebbe, per quanto se ne sa.
   */
  readonly obstacle: MergeObstacle | null;
  readonly reviews: ReadonlyArray<Review>;
  readonly state: RequestState;
  readonly summary: ChangeRequestSummary;
}

export interface ChangeRequestCheckOutInput {
  /**
   * Ultimo commit che l'utente ha visto. Se intanto ce n'è un altro non succede nulla.
   */
  readonly head: CommitId;
  /**
   * Che cosa fare se delle modifiche locali sono d'intralcio.
   */
  readonly localChanges: LocalChanges;
  readonly number: number;
  readonly place: ProjectPlace;
  readonly repository: RepositoryId;
}

export interface ChangeRequestCreateInput {
  readonly body: string;
  /**
   * Nome del branch in quel remoto.
   */
  readonly branch: ReferenceName;
  /**
   * Branch del progetto in cui unirlo.
   */
  readonly into: ReferenceName;
  readonly isDraft: boolean;
  /**
   * Progetto in cui aprirla.
   */
  readonly place: ProjectPlace;
  /**
   * Remoto con il branch da unire. Può essere quello di un fork.
   */
  readonly remote: ReferenceName;
  readonly repository: RepositoryId;
  /**
   * Account a cui chiedere una revisione.
   */
  readonly reviewers: ReadonlyArray<string>;
  readonly title: string;
}

export interface ChangeRequestFetchInput {
  /**
   * Come li dice `change_request.read`.
   */
  readonly base: CommitId;
  readonly head: CommitId;
  readonly place: ProjectPlace;
  readonly repository: RepositoryId;
}

export interface ChangeRequestListInput {
  /**
   * Uno dei progetti proposti. Se manca è quello in cui di solito si aprono.
   */
  readonly place?: ProjectPlace | null;
  readonly repository: RepositoryId;
}

export interface ChangeRequestMarkReadyInput {
  readonly number: number;
  readonly place: ProjectPlace;
}

export interface ChangeRequestMergeInput {
  /**
   * Ultimo commit che l'utente ha guardato: se ne è arrivato un altro non si unisce nulla.
   */
  readonly head: CommitId;
  /**
   * Branch in cui l'utente ha visto che va: chi l'ha aperta può averlo cambiato.
   */
  readonly into: ReferenceName;
  readonly number: number;
  readonly place: ProjectPlace;
  readonly way: MergeWay;
}

export interface ChangeRequestProposeInput {
  /**
   * Branch locale da proporre.
   */
  readonly branch: ReferenceName;
  /**
   * Branch del progetto in cui andrebbe unito.
   */
  readonly into: ReferenceName;
  /**
   * Progetto in cui aprirla.
   */
  readonly place: ProjectPlace;
  readonly repository: RepositoryId;
}

export interface ChangeRequestReadInput {
  readonly number: number;
  readonly place: ProjectPlace;
  readonly repository: RepositoryId;
}

export interface ChangeRequestReadTargetInput {
  readonly place: ProjectPlace;
}

export interface ChangeRequestReviewInput {
  /**
   * Ultimo commit che l'utente ha guardato.
   */
  readonly head: CommitId;
  /**
   * Branch in cui va, per quanto ne sa l'utente.
   */
  readonly into: ReferenceName;
  readonly number: number;
  readonly place: ProjectPlace;
  /**
   * Lo legge chiunque può vedere la richiesta. Può essere vuoto solo approvando.
   */
  readonly text: string;
  readonly verdict: Verdict;
}

/**
 * Una richiesta aperta, per un elenco.
 */
export interface ChangeRequestSummary {
  /**
   * Manca se il suo account non c'è più.
   */
  readonly author: Person | null;
  /**
   * Branch da unire, e dove si trova.
   */
  readonly branch: ReferenceName;
  readonly checks: ChecksState;
  /**
   * Secondi dal 1970.
   */
  readonly createdAt: number | null;
  /**
   * Ultimo commit del branch da unire.
   */
  readonly head: CommitId;
  /**
   * Branch in cui unirlo.
   */
  readonly into: ReferenceName;
  readonly isDraft: boolean;
  /**
   * Vero se qualcuno ha chiesto una revisione a chi guarda, e non l'ha ancora data.
   */
  readonly isWaitingForMe: boolean;
  /**
   * Con cui la si riconosce nel suo progetto, come 12 in `#12`.
   */
  readonly number: number;
  readonly source: RequestSource;
  readonly title: string;
}

export interface ChangedLines {
  readonly added: number;
  readonly removed: number;
}

/**
 * Un controllo: la compilazione, le prove, …
 */
export interface Check {
  readonly name: string;
  /**
   * Quanto è durato, se è finito.
   */
  readonly seconds: number | null;
  readonly state: CheckState;
}

export type CheckState =
  | 'running' | 'passed' | 'failed'
  | 'skipped';

/**
 * Com'è andato, tutto insieme, ciò che il servizio controlla da sé.
 */
export type ChecksState =
  | 'running' | 'passed' | 'failed'
  | 'none';

/**
 * File scelti dall'utente: sempre almeno uno.
 *
 * Per git un elenco vuoto vuol dire "tutti": non deve poterci arrivare per sbaglio.
 */
export type ChosenFiles = ReadonlyArray<RepositoryPath>;

/**
 * Righe cambiate scelte dall'utente. I numeri partono da 1.
 */
export interface ChosenLines {
  /**
   * Fra quelle aggiunte, con il numero che hanno nella versione nuova.
   */
  readonly added: ReadonlyArray<number>;
  /**
   * Fra quelle tolte, con il numero che hanno nella versione di prima.
   */
  readonly removed: ReadonlyArray<number>;
}

/**
 * Repository appena scaricato, e aperto.
 */
export interface Cloned {
  readonly files: FirstFiles;
  readonly repository: Repository;
}

export interface CommandEnding {
  /**
   * Ciò che hanno risposto git e i programmi che ha avviato. Di una lettura, solo gli errori.
   */
  readonly answer: string;
  readonly elapsedMs: number;
  readonly outcome: CommandOutcome;
}

/**
 * Ultimi comandi eseguiti da Talea, da quando è aperta.
 */
export interface CommandNews {
  /**
   * Dal più vecchio. Uno già noto sostituisce quello che si aveva.
   */
  readonly commands: ReadonlyArray<LoggedCommand>;
  /**
   * Da indicare la prossima volta.
   */
  readonly revision: number;
}

/**
 * Com'è finito un comando.
 */
export type CommandOutcome =
  | { readonly code: number | null; readonly kind: 'exited' }
  | { readonly kind: 'stopped' }
  | { readonly kind: 'not_started' };

export interface CommandsReadInput {
  /**
   * Revisione a cui si era arrivati: ci sono solo i comandi cominciati o finiti dopo. Zero per averli tutti.
   */
  readonly after: number;
  readonly repository: RepositoryId;
}

export interface CommitAmendInput {
  readonly message: CommitMessage;
  readonly repository: RepositoryId;
}

export interface CommitCherryPickInput {
  readonly commit: CommitId;
  /**
   * Che cosa fare se delle modifiche locali sono d'intralcio.
   */
  readonly localChanges: LocalChanges;
  readonly repository: RepositoryId;
}

export interface CommitCreateInput {
  /**
   * File da mettere in stage prima, solo se lo stage è vuoto. Se poi il commit non riesce, lo stage
   * torna vuoto.
   */
  readonly files: ReadonlyArray<RepositoryPath>;
  readonly message: CommitMessage;
  readonly repository: RepositoryId;
}

export interface CommitDetails {
  readonly author: Signature;
  /**
   * Testo dopo la prima riga. Spesso è vuoto.
   */
  readonly body: string;
  /**
   * Chi lo ha registrato: di solito l'autore, un altro dopo un rebase o un merge dal sito.
   */
  readonly committer: Signature;
  readonly id: CommitId;
  readonly parents: ReadonlyArray<CommitId>;
  readonly subject: string;
}

export interface CommitFilesInput {
  readonly commit: CommitId;
  readonly repository: RepositoryId;
  /**
   * Con che commit confrontarlo. Se manca è quello che lo precede.
   */
  readonly since?: CommitId | null;
}

/**
 * Identificatore completo di un commit: 40 cifre esadecimali con SHA-1, 64 con SHA-256.
 *
 * In memoria è binario, perché di una storia lunga se ne tengono molti; fuori da qui è testo.
 */
export type CommitId = string;

export interface CommitInterruptInput {
  readonly repository: RepositoryId;
}

export interface CommitLineCountsInput {
  readonly commit: CommitId;
  readonly repository: RepositoryId;
  /**
   * Con che commit confrontarlo. Se manca è quello che lo precede.
   */
  readonly since?: CommitId | null;
}

/**
 * Messaggio di un commit: ha sempre un titolo.
 */
export type CommitMessage = string;

/**
 * Com'è andato un commit.
 */
export type CommitOutcome =
  | { readonly commit: CommitId; readonly kind: 'created' }
  | { readonly kind: 'refused'; readonly output: string }
  | { readonly kind: 'nothing_staged' };

/**
 * Immagine di chi ha scritto un commit.
 */
export interface CommitPicture {
  readonly commit: CommitId;
  /**
   * Manca se chi l'ha scritto non ha un account, o se il suo non ha un'immagine.
   */
  readonly picture: PictureId | null;
}

export interface CommitRevertInput {
  readonly commit: CommitId;
  /**
   * Che cosa fare se delle modifiche locali sono d'intralcio.
   */
  readonly localChanges: LocalChanges;
  readonly repository: RepositoryId;
}

export interface CommitShowInput {
  readonly commit: CommitId;
  readonly repository: RepositoryId;
}

/**
 * Ciò che basta per riconoscere un commit.
 */
export interface CommitSummary {
  readonly author: string;
  readonly commit: CommitId;
  readonly subject: string;
}

export interface ConflictChooseInput {
  readonly path: RepositoryPath;
  readonly repository: RepositoryId;
  readonly side: ConflictSide;
}

export type ConflictContent =
  | { readonly encoding: TextEncoding; readonly isWrittenByHand: boolean; readonly kind: 'text'; readonly lineEnding: LineEnding; readonly parts: ReadonlyArray<ConflictPart>; readonly source: ConflictSource; readonly version: ConflictVersion }
  | { readonly conflict: ConflictKind; readonly isWrittenByHand: boolean; readonly kind: 'whole'; readonly reason: WholeReason };

/**
 * Che cosa hanno fatto al file le due parti: "nostra" è quella corrente, "loro" quella in arrivo.
 */
export type ConflictKind =
  | 'both_modified'
  | 'both_added'
  | 'both_deleted'
  | 'added_by_us'
  | 'added_by_them'
  | 'deleted_by_us'
  | 'deleted_by_them';

export interface ConflictOpenEditorInput {
  /**
   * Se era risolto scegliendo una versione torna in conflitto, con tutte e due. Se era risolto a mano si
   * apre com'è.
   */
  readonly path: RepositoryPath;
  readonly repository: RepositoryId;
}

/**
 * Un pezzo di file.
 */
export type ConflictPart =
  | { readonly kind: 'same'; readonly lines: ReadonlyArray<string> }
  | { readonly from: ConflictSide; readonly kind: 'joined'; readonly lines: ReadonlyArray<string>; readonly other: ReadonlyArray<string> }
  | { readonly base: ReadonlyArray<string> | null; readonly kind: 'clash'; readonly ours: ReadonlyArray<string>; readonly theirs: ReadonlyArray<string> };

export interface ConflictReadInput {
  readonly path: RepositoryPath;
  readonly repository: RepositoryId;
}

export interface ConflictReopenInput {
  readonly path: RepositoryPath;
  readonly repository: RepositoryId;
}

export interface ConflictResolveInput {
  readonly path: RepositoryPath;
  readonly repository: RepositoryId;
}

/**
 * Una delle due parti di un conflitto: "nostra" è quella corrente, "loro" quella in arrivo.
 */
export type ConflictSide =
  | 'ours'
  | 'theirs';

/**
 * Riconosce le versioni da cui viene un file in conflitto.
 */
export type ConflictSource = string;

/**
 * Riconosce le versioni e il file che l'utente aveva davanti.
 */
export type ConflictVersion = string;

export interface ConflictWriteInput {
  readonly path: RepositoryPath;
  readonly repository: RepositoryId;
  /**
   * Il file intero, con i suoi fine riga.
   */
  readonly text: string;
  /**
   * Quella letta con `conflict.read`: se da allora è cambiato qualcosa non si scrive nulla.
   */
  readonly version: ConflictVersion;
}

/**
 * File con un conflitto ancora da risolvere.
 */
export interface ConflictedFile {
  readonly conflict: ConflictKind;
  readonly path: string;
}

/**
 * Account con cui l'utente si è fatto riconoscere da un server.
 */
export interface ConnectedAccount {
  readonly person: Person;
  readonly server: ServerAddress;
  readonly service: HostingService;
  readonly state: AccountState;
}

/**
 * Una richiesta appena aperta.
 */
export interface CreatedRequest {
  /**
   * Falso se il servizio non ha voluto chiedere la revisione a tutti: la richiesta c'è comunque.
   */
  readonly areReviewersAsked: boolean;
  readonly number: number;
}

/**
 * Un branch di un remoto, per decidere se toglierlo.
 */
export interface DeletedBranch {
  readonly commit: CommitId;
  /**
   * Commit che si trovano solo lì.
   */
  readonly onlyThere: MissingCommits;
}

export interface DiffCommitInput {
  readonly commit: CommitId;
  /**
   * Percorso relativo alla radice, come compare nell'elenco dei file.
   */
  readonly path: RepositoryPath;
  /**
   * Nome precedente, se il file è stato rinominato.
   */
  readonly previousPath?: RepositoryPath | null;
  readonly repository: RepositoryId;
  /**
   * Con che commit confrontarlo. Se manca è quello che lo precede.
   */
  readonly since?: CommitId | null;
}

export interface DiffConflictedInput {
  /**
   * Percorso relativo alla radice, come compare nell'elenco dei file.
   */
  readonly path: RepositoryPath;
  readonly repository: RepositoryId;
}

export interface DiffStagedInput {
  /**
   * Percorso relativo alla radice, come compare nell'elenco dei file.
   */
  readonly path: RepositoryPath;
  /**
   * Nome precedente, se il file è stato rinominato.
   */
  readonly previousPath?: RepositoryPath | null;
  readonly repository: RepositoryId;
}

export interface DiffUnstagedInput {
  /**
   * Percorso relativo alla radice, come compare nell'elenco dei file.
   */
  readonly path: RepositoryPath;
  readonly repository: RepositoryId;
}

export interface DiffUntrackedInput {
  /**
   * Percorso relativo alla radice, come compare nell'elenco dei file.
   */
  readonly path: RepositoryPath;
  readonly repository: RepositoryId;
}

export interface DifferencePart {
  readonly kind: PartKind;
  /**
   * Righe senza il carattere di fine riga. Con le righe di Windows resta il `\r` finale.
   */
  readonly lines: ReadonlyArray<string>;
}

/**
 * Riconosce la differenza che l'utente aveva davanti quando ha scelto le righe.
 */
export type DifferenceVersion = string;

export interface DiscardAllInput {
  readonly repository: RepositoryId;
}

export interface DiscardFilesInput {
  /**
   * Tornano alla versione in stage. Quelli che git non conosce finiscono nel cestino.
   */
  readonly files: ChosenFiles;
  readonly repository: RepositoryId;
}

export interface DiscardLinesInput {
  readonly lines: ChosenLines;
  readonly path: RepositoryPath;
  readonly repository: RepositoryId;
  /**
   * Differenza in cui sono state scelte.
   */
  readonly version: DifferenceVersion;
}

/**
 * Tratto di linea fra una riga e la successiva.
 */
export interface Edge {
  readonly color: number;
  readonly from: number;
  readonly style: EdgeStyle;
  readonly to: number;
}

export type EdgeStyle =
  | 'solid'
  | 'dashed';

/**
 * Editor trovato sul PC.
 */
export interface Editor {
  readonly id: KnownEditor;
  /**
   * Nome del prodotto, uguale in ogni lingua.
   */
  readonly name: string;
}

export interface EditorChooseInput {
  readonly editor: KnownEditor;
}

export type EditorListInput = Record<string, never>;

/**
 * Codice stabile di un errore, tradotto dall'interfaccia in un testo per l'utente.
 *
 * I tipi TypeScript generati obbligano `ui/src/i18n` ad avere un testo per ogni codice.
 */
export type ErrorCode =
  | 'git_not_found'
  | 'git_version_unsupported'
  | 'git_command_failed'
  | 'git_timed_out'
  | 'git_output_invalid'
  | 'path_not_found'
  | 'repository_not_found'
  | 'repository_not_open'
  | 'repository_not_trusted'
  | 'repository_outside_allowed_roots'
  | 'repository_without_work_tree'
  | 'work_tree_elsewhere'
  | 'git_folder_exposed'
  | 'repository_not_watchable'
  | 'repository_busy'
  | 'files_changed'
  | 'file_not_writable'
  | 'file_obstructed'
  | 'lines_not_selectable'
  | 'programs_not_trusted'
  | 'programs_changed'
  | 'settings_would_change'
  | 'change_interrupted'
  | 'identity_unknown'
  | 'signing_failed'
  | 'name_taken'
  | 'name_not_allowed'
  | 'branch_in_use'
  | 'files_in_the_way'
  | 'hidden_changes_in_the_way'
  | 'local_changes_stashed'
  | 'local_changes_trashed'
  | 'folder_not_empty'
  | 'work_tree_has_changes'
  | 'operation_paused'
  | 'nothing_paused'
  | 'conflicts_left'
  | 'conflict_markers_left'
  | 'character_not_allowed'
  | 'merge_not_started'
  | 'operation_half_abandoned'
  | 'cannot_fast_forward'
  | 'no_commits'
  | 'editor_unknown'
  | 'editor_not_started'
  | 'nothing_to_undo'
  | 'nothing_to_stash'
  | 'undo_not_possible'
  | 'undo_blocked'
  | 'not_on_branch'
  | 'no_upstream'
  | 'remote_branch_missing'
  | 'branches_confused'
  | 'remote_unknown'
  | 'remote_unreachable'
  | 'remote_not_found'
  | 'access_denied'
  | 'server_not_trusted'
  | 'remote_branches_elsewhere'
  | 'remotes_overlap'
  | 'service_unreachable'
  | 'service_answer_invalid'
  | 'service_refused'
  | 'sign_in_not_available'
  | 'account_not_connected'
  | 'account_not_accepted'
  | 'account_not_allowed'
  | 'keychain_unavailable'
  | 'organization_not_approved'
  | 'project_not_found'
  | 'change_request_changed'
  | 'change_request_not_mergeable'
  | 'too_many_requests'
  | 'browser_not_opened'
  | 'settings_not_saved'
  | 'operation_unknown'
  | 'operation_input_invalid'
  | 'session_required'
  | 'login_code_invalid'
  | 'request_rejected'
  | 'internal';

export type FetchOutcome =
  | 'done'
  | 'skipped';

/**
 * Ciò che porta una richiesta: i cambiamenti di `commit` rispetto a `since`.
 */
export interface FetchedRequest {
  readonly commit: CommitId;
  readonly since: CommitId;
}

/**
 * Modifica di un singolo file.
 */
export interface FileChange {
  readonly change: ChangeKind;
  /**
   * Percorso relativo alla radice del repository, con `/` come separatore.
   */
  readonly path: string;
}

export type FileDifference =
  | { readonly kind: 'text'; readonly newEndsWithNewline: boolean; readonly oldEndsWithNewline: boolean; readonly parts: ReadonlyArray<DifferencePart>; readonly version: DifferenceVersion | null }
  | { readonly kind: 'binary' }
  | { readonly kind: 'too_large' }
  | { readonly kind: 'same_content' };

/**
 * Com'è andata la loro prima scrittura. La storia c'è comunque tutta.
 *
 * Quelli che mancano sembrano eliminati: scartando quelle modifiche si riprova.
 */
export type FirstFiles =
  | { readonly kind: 'written' }
  | { readonly kind: 'interrupted' }
  | { readonly kind: 'missing'; readonly reason: string };

/**
 * Che cosa basta fare con un repository malevolo perché possa eseguire codice.
 */
export type GitDanger =
  | 'opening'
  | 'cloning';

/**
 * Un git assente non impedisce a Talea di avviarsi: l'interfaccia spiega come rimediare.
 */
export type GitInfo =
  | { readonly danger: GitDanger | null; readonly kind: 'available'; readonly version: string }
  | { readonly code: ErrorCode; readonly detail: string; readonly kind: 'unavailable' };

export interface HardReset {
  /**
   * File di cui la versione di prima è nel cestino: conteneva qualcosa che git non registra.
   */
  readonly keptInTrash: ReadonlyArray<string>;
}

/**
 * Punto in cui si trova la cartella di lavoro.
 */
export type Head =
  | { readonly commit: CommitId; readonly kind: 'branch'; readonly name: string }
  | { readonly commit: CommitId; readonly kind: 'detached' }
  | { readonly kind: 'unborn'; readonly name: string };

export interface HeadDetachInput {
  readonly commit: CommitId;
  /**
   * Che cosa fare se delle modifiche locali sono d'intralcio.
   */
  readonly localChanges: LocalChanges;
  readonly repository: RepositoryId;
}

export interface HistoryAuthorsInput {
  readonly repository: RepositoryId;
}

export interface HistoryColorsInput {
  readonly repository: RepositoryId;
  readonly view?: HistoryView;
}

export interface HistoryFindInput {
  readonly query: HistoryQuery;
  readonly repository: RepositoryId;
  readonly view?: HistoryView;
}

export interface HistoryLocateInput {
  readonly commit: CommitId;
  readonly repository: RepositoryId;
  readonly view?: HistoryView;
}

export interface HistoryMatches {
  /**
   * Storia a cui si riferiscono le righe.
   */
  readonly revision: number;
  /**
   * Righe trovate, dall'alto.
   */
  readonly rows: ReadonlyArray<number>;
}

export interface HistoryPlace {
  /**
   * Storia a cui si riferisce la riga.
   */
  readonly revision: number;
  /**
   * Assente se la vista non mostra il commit.
   */
  readonly row: number | null;
}

export interface HistoryPublishedInput {
  readonly repository: RepositoryId;
  /**
   * Commit da cui non si toccherebbe più nulla, o branch su cui si sposterebbero gli altri.
   */
  readonly since: Since;
}

/**
 * Condizioni che un commit deve rispettare tutte insieme.
 */
export interface HistoryQuery {
  /**
   * Nome esatto dell'autore.
   */
  readonly author?: string | null;
  /**
   * File o cartella che il commit deve cambiare, relativo alla radice e con `/` come separatore.
   *
   * Lo scrive l'utente: uno che porta fuori dal repository non è un errore, solo non lo cambia
   * nessun commit.
   */
  readonly path?: string | null;
  /**
   * Secondi dal 1970: restano i commit da quel momento in poi.
   */
  readonly since?: number | null;
  /**
   * Parole da trovare nel messaggio o nell'autore, senza distinguere maiuscole e minuscole. Una
   * di almeno quattro caratteri può anche essere l'inizio di uno SHA.
   */
  readonly text?: string;
}

export interface HistoryRow {
  /**
   * Vuoto per le modifiche messe da parte.
   */
  readonly author: string;
  /**
   * Con cui un servizio riconosce chi l'ha scritto.
   */
  readonly authorEmail: string;
  /**
   * 0 per la storia del branch corrente, da 1 a 5 per le altre linee.
   */
  readonly color: number;
  /**
   * Secondi dal 1970.
   */
  readonly committedAt: number;
  /**
   * Tratti che scendono alla riga successiva.
   */
  readonly edges: ReadonlyArray<Edge>;
  readonly id: CommitId;
  readonly kind: RowKind;
  readonly lane: number;
  readonly subject: string;
}

/**
 * Parte della storia da disegnare.
 */
export interface HistoryRows {
  /**
   * Riga del commit su cui si lavora, se è fra quelle note.
   */
  readonly headRow: number | null;
  readonly isComplete: boolean;
  /**
   * Corsie che bastano quasi sempre.
   */
  readonly laneCount: number;
  /**
   * Quando cambia, le righe ricevute prima non valgono più.
   */
  readonly revision: number;
  /**
   * Righe note finora: aumentano finché `isComplete` è falso.
   */
  readonly rowCount: number;
  readonly rows: ReadonlyArray<HistoryRow>;
}

export interface HistoryRowsInput {
  readonly count: number;
  /**
   * Prima riga richiesta.
   */
  readonly from: number;
  readonly repository: RepositoryId;
  readonly view?: HistoryView;
}

/**
 * Quali commit mostrare. Senza indicazioni si vede tutto.
 */
export interface HistoryView {
  /**
   * Branch nascosti, con il nome completo: per esempio `refs/heads/main`.
   */
  readonly hidden?: ReadonlyArray<string>;
  /**
   * Branch da vedere da solo, con il nome completo.
   */
  readonly isolated?: string | null;
  /**
   * Restano solo i commit che corrispondono, collegati all'antenato più vicino.
   */
  readonly only?: HistoryQuery | null;
}

/**
 * Un progetto di un servizio, visto da un repository.
 */
export interface HostedProject {
  readonly place: ProjectPlace;
  /**
   * Remoto che ci porta. Manca se il repository non ne ha, come per il progetto da cui nasce un fork.
   */
  readonly remote: string | null;
  readonly service: HostingService;
}

/**
 * Di che servizio si tratta. Lo stesso programma può girare su più server.
 */
export type HostingService =
  | 'github'
  | 'gitlab';

/**
 * Nome ed email di chi firma i commit.
 */
export interface Identity {
  readonly email: string;
  readonly name: string;
}

export interface IdentityReadInput {
  readonly repository: RepositoryId;
}

export interface IdentitySaveInput {
  readonly identity: Identity;
  readonly repository: RepositoryId;
  readonly scope: IdentityScope;
}

/**
 * Per quali repository vale un'identità.
 */
export type IdentityScope =
  | 'only_here'
  | 'everywhere';

export type KnownEditor =
  | 'visual_studio_code'
  | 'vs_codium'
  | 'cursor'
  | 'zed'
  | 'sublime_text'
  | 'notepad_plus_plus'
  | 'notepad'
  | 'text_edit'
  | 'gnome_text_editor'
  | 'gedit'
  | 'kate'
  | 'mousepad';

/**
 * Identità come la conosce git: può mancarne una parte.
 */
export interface KnownIdentity {
  readonly email: string | null;
  readonly name: string | null;
}

export interface KnownRemotes {
  /**
   * Nome di quello con cui lavora il branch corrente. Manca se non si capisce quale sia.
   */
  readonly current: string | null;
  /**
   * I branch e i tag che non si scaricano. Si sanno dopo essersi collegati.
   */
  readonly leftOut: ReadonlyArray<LeftOutName>;
  readonly remotes: ReadonlyArray<Remote>;
  /**
   * Nome di quello a cui invia, se non è lo stesso.
   */
  readonly sending: string | null;
}

/**
 * Un branch o un tag di un remoto che non si scarica, perché qui git non può ricordarlo.
 */
export interface LeftOutName {
  readonly isTag: boolean;
  readonly name: string;
  readonly remote: string;
  readonly why: WhyLeftOut;
}

/**
 * Righe cambiate in un file.
 */
export interface LineCount {
  /**
   * Assente per i file binari, in cui non esistono righe.
   */
  readonly lines: ChangedLines | null;
  readonly path: string;
}

export type LineEnding =
  | 'lf'
  | 'crlf';

/**
 * Cartella di lavoro dello stesso repository.
 */
export interface LinkedWorkTree {
  /**
   * Branch su cui si trova. Assente se è su un commit senza branch.
   */
  readonly branch: string | null;
  readonly commit: CommitId | null;
  readonly isCurrent: boolean;
  readonly path: string;
}

export interface ListedRequest {
  /**
   * Branch locale in cui la si prova. Può non esserci ancora.
   */
  readonly localBranch: ReferenceName;
  readonly request: ChangeRequestSummary;
}

export interface LocalBranch {
  readonly commit: CommitId;
  readonly name: string;
  /**
   * Branch seguito, per esempio `origin/main`. Può non esistere più.
   */
  readonly upstream: string | null;
}

/**
 * Che cosa fare delle modifiche locali.
 */
export type LocalChanges =
  | 'keep'
  | 'put_aside';

/**
 * Comando eseguito, o in corso.
 */
export interface LoggedCommand {
  /**
   * Ciò che segue `git`. Mancano le opzioni con cui Talea lo protegge; le password sono nascoste.
   */
  readonly arguments: ReadonlyArray<string>;
  /**
   * Manca finché è in corso.
   */
  readonly ending: CommandEnding | null;
  readonly fileCount: number;
  /**
   * File a cui si limita, se li riceve a parte. Solo i primi.
   */
  readonly files: ReadonlyArray<string>;
  /**
   * Vero se riceve altri dati, che qui non compaiono.
   */
  readonly hasInput: boolean;
  /**
   * Numero progressivo: più è alto, più è recente.
   */
  readonly id: number;
  /**
   * Vero se può modificare il repository.
   */
  readonly isChange: boolean;
  /**
   * Operazione che lo ha chiesto. Manca se il lavoro continua in sottofondo.
   */
  readonly operation: string | null;
  /**
   * Richiesta di cui fa parte, con lo stesso nome che ha nei log su disco.
   */
  readonly request: RequestId | null;
  /**
   * Quando è cominciato, in millisecondi dal 1970.
   */
  readonly startedAt: number;
}

export interface MergeFastForwardInput {
  readonly branch: AnyBranch;
  /**
   * Che cosa fare se delle modifiche locali sono d'intralcio.
   */
  readonly localChanges: LocalChanges;
  readonly repository: RepositoryId;
}

export type MergeObstacle =
  | 'draft' | 'conflicts' | 'checks_failed' | 'checks_running' | 'review_missing' | 'changes_requested'
  | 'discussions_open'
  | 'outdated'
  | 'undecided'
  | 'other_rule';

export interface MergeStartInput {
  readonly branch: AnyBranch;
  /**
   * Che cosa fare se delle modifiche locali sono d'intralcio.
   */
  readonly localChanges: LocalChanges;
  readonly repository: RepositoryId;
}

/**
 * Come unire una richiesta.
 */
export type MergeWay =
  | 'usual'
  | 'merge'
  | 'squash'
  | 'rebase';

/**
 * Commit che da una parte ci sono, e dall'altra mancano.
 */
export interface MissingCommits {
  /**
   * I più recenti, se sono molti.
   */
  readonly commits: ReadonlyArray<CommitSummary>;
  readonly total: number;
}

/**
 * Lavoro in rete in corso.
 */
export interface NetworkActivity {
  readonly isAutomatic: boolean;
  /**
   * Operazione che lo ha cominciato.
   */
  readonly operation: string;
  /**
   * Senza una risposta non va avanti.
   */
  readonly question: NetworkQuestion | null;
  readonly remote: string;
  /**
   * Manca finché l'altro computer non risponde.
   */
  readonly transfer: Transfer | null;
}

export interface NetworkAnswerInput {
  readonly answer: QuestionAnswer;
  /**
   * Quella che l'utente ha visto.
   */
  readonly question: number;
  /**
   * Se manca, è quello che si sta clonando.
   */
  readonly repository?: RepositoryId | null;
}

export interface NetworkInterruptInput {
  /**
   * Se manca, è quello che si sta clonando.
   */
  readonly repository?: RepositoryId | null;
}

/**
 * Domanda che aspetta una risposta.
 */
export interface NetworkQuestion {
  readonly about: QuestionAbout;
  /**
   * Da indicare rispondendo: nel frattempo la domanda può essere un'altra.
   */
  readonly id: number;
}

export interface NetworkReadInput {
  /**
   * Se manca, è quello che si sta clonando.
   */
  readonly repository?: RepositoryId | null;
}

/**
 * Modifica che si può annullare.
 */
export interface NextUndo {
  readonly change: UndoLabel;
  /**
   * Numero da indicare a `undo.last`.
   */
  readonly step: number;
}

export type OpenRequests =
  | { readonly kind: 'no_service' }
  | { readonly kind: 'no_account'; readonly server: ServerAddress; readonly service: HostingService }
  | { readonly current: HostedProject; readonly kind: 'found'; readonly projects: ReadonlyArray<HostedProject>; readonly requests: ReadonlyArray<ListedRequest>; readonly total: number; readonly usual: ReferenceName | null };

export type Opinion =
  | 'approved' | 'changes_requested'
  | 'awaited'
  | 'commented';

/**
 * Che cosa andrebbe perso mettendo il branch corrente al posto di quello del remoto.
 */
export type OverwriteForecast =
  | { readonly difference: RemoteDifference; readonly kind: 'ready' }
  | { readonly kind: 'nothing_there' }
  | { readonly choice: UndecidedPlace; readonly kind: 'undecided' };

export type Page =
  | { readonly kind: 'sign_in' }
  | { readonly kind: 'permissions'; readonly server: ServerAddress }
  | { readonly kind: 'change_request'; readonly number: number; readonly place: ProjectPlace };

export interface PageOpenInput {
  readonly page: Page;
}

export type PartKind =
  | 'same'
  | 'removed'
  | 'added';

export interface PausedAbortInput {
  /**
   * Ciò che l'utente vede in pausa: se nel frattempo è cambiato, la richiesta viene rifiutata.
   */
  readonly paused: PausedOperation;
  readonly repository: RepositoryId;
}

export interface PausedContinueInput {
  /**
   * Ciò che l'utente vede in pausa: se nel frattempo è cambiato, la richiesta viene rifiutata.
   */
  readonly paused: PausedOperation;
  readonly repository: RepositoryId;
}

/**
 * Operazione che aspetta l'utente, di solito per dei conflitti da risolvere.
 *
 * Si legge sempre dal repository: può essere iniziata anche da un altro programma.
 */
export type PausedOperation =
  | { readonly commit: CommitId; readonly from: string | null; readonly kind: 'merge' }
  | { readonly branch: string | null; readonly commit: CommitId | null; readonly kind: 'rebase'; readonly onto: CommitId; readonly step: number; readonly total: number }
  | { readonly commit: CommitId | null; readonly kind: 'cherry_pick'; readonly remaining: number }
  | { readonly commit: CommitId | null; readonly kind: 'revert'; readonly remaining: number }
  | { readonly kind: 'apply_patches'; readonly step: number; readonly total: number }
  | { readonly kind: 'work_return'; readonly stash: CommitId };

export interface PausedSkipInput {
  /**
   * Ciò che l'utente vede in pausa: se nel frattempo è cambiato, la richiesta viene rifiutata.
   */
  readonly paused: PausedOperation;
  readonly repository: RepositoryId;
}

/**
 * Una persona, per come la conosce un servizio. Nome e identificativo li sceglie lei: sono testo da mostrare.
 */
export interface Person {
  readonly login: string;
  /**
   * Manca se non l'ha scritto.
   */
  readonly name: string | null;
  /**
   * Manca se non ne ha una, o se sta su un server che non è del servizio.
   */
  readonly picture: PictureId | null;
}

/**
 * Immagine di una persona. È un'impronta, non un indirizzo: chi la chiede non sceglie da dove scaricarla.
 */
export type PictureId = string;

/**
 * I formati che un browser sa mostrare. I disegni no: possono contenere altro.
 */
export type PictureKind =
  | 'png'
  | 'jpeg'
  | 'gif'
  | 'webp';

export interface PictureOfAuthorsInput {
  /**
   * Ne basta uno per autore. Contano i primi 120.
   */
  readonly commits: ReadonlyArray<CommitId>;
  readonly repository: RepositoryId;
}

export interface PictureReadInput {
  readonly picture: PictureId;
}

/**
 * Programma che può partire mentre git lavora su un repository, o impostazione che può farne partire.
 */
export interface Program {
  /**
   * Comando, o valore dell'impostazione.
   */
  readonly command: string;
  /**
   * Vero se l'ha scelto il repository; falso se viene dalla configurazione dell'utente o del PC.
   */
  readonly isFromRepository: boolean;
  readonly kind: ProgramKind;
  /**
   * Che cosa lo indica: un'impostazione come `filter.lfs.process`, un hook come `hooks/pre-commit`, o
   * un'operazione in pausa come `rebase`.
   */
  readonly origin: string;
  /**
   * Impronta del contenuto, per un file: se cambia, è un altro programma con lo stesso nome.
   */
  readonly version: string | null;
}

export type ProgramKind =
  | 'program'
  | 'setting';

export interface ProgramUse {
  /**
   * Vero se l'utente si fida del repository: i suoi programmi possono partire. Altrimenti il
   * repository si può solo leggere, e un file che passa da un filtro può sembrare modificato anche
   * se non lo è.
   */
  readonly isTrusted: boolean;
  /**
   * Tutti i programmi, prima quelli scelti dal repository. Non dipendono dai file indicati: con la
   * fiducia dell'utente può partire ognuno di loro.
   */
  readonly programs: ReadonlyArray<Program>;
  /**
   * Vero se uno dei file indicati passa da un filtro.
   */
  readonly usesFilters: boolean;
}

/**
 * Progetto su cui un account può lavorare.
 */
export interface Project {
  /**
   * Da dove si clona.
   */
  readonly address: string;
  /**
   * Secondi dal 1970. Manca se non ci ha ancora lavorato nessuno.
   */
  readonly changedAt: number | null;
  /**
   * Vuota se nessuno l'ha scritta.
   */
  readonly description: string;
  readonly isPrivate: boolean;
  readonly path: ProjectPath;
}

export interface ProjectListInput {
  /**
   * `next` della parte precedente. Manca per la prima.
   */
  readonly after?: string | null;
  readonly server: ServerAddress;
}

/**
 * Una parte dell'elenco dei progetti.
 */
export interface ProjectPage {
  /**
   * Con che cosa chiedere la parte successiva. Manca se è l'ultima.
   */
  readonly next: string | null;
  /**
   * Dal più recente.
   */
  readonly projects: ReadonlyArray<Project>;
}

/**
 * Posto di un progetto in un servizio, come `team/app`. Su GitLab i gruppi possono essere più di uno.
 */
export type ProjectPath = string;

/**
 * Dove si trova un progetto.
 */
export interface ProjectPlace {
  readonly project: ProjectPath;
  readonly server: ServerAddress;
}

export interface Proposal {
  readonly body: string;
  /**
   * Quanti commit porta. Manca se qui non si conosce il branch in cui va unita.
   */
  readonly commits: number | null;
  readonly title: string;
}

export interface PullMergeInput {
  readonly repository: RepositoryId;
}

/**
 * Com'è andato un pull. Ciò che è stato scaricato resta comunque.
 */
export type PullOutcome =
  | { readonly kind: 'up_to_date' }
  | { readonly from: string; readonly isWorkStashed: boolean; readonly keptInTrash: ReadonlyArray<string>; readonly kind: 'done'; readonly received: number; readonly withdrawn: number }
  | { readonly kind: 'conflicts' }
  | { readonly kind: 'paused' }
  | { readonly kind: 'refused'; readonly output: string }
  | { readonly from: AnyBranch; readonly kind: 'rewritten'; readonly last: CommitId; readonly own: number; readonly withdrawn: ReadonlyArray<CommitSummary> }
  | { readonly kind: 'branch_changed' };

export interface PullRebaseInput {
  readonly repository: RepositoryId;
  /**
   * L'ultimo dei commit che l'utente ha visto non esserci più nel remoto, e che non vuole tenere: è `last` in
   * [`PullOutcome::Rewritten`]. Senza, se Talea non è sicura che siano stati tolti lo chiede.
   */
  readonly withdrawn?: CommitId | null;
}

export interface PullStartInput {
  readonly repository: RepositoryId;
}

export interface PushBranchInput {
  readonly repository: RepositoryId;
  /**
   * Vero per inviare anche i tag di quei commit, se hanno un messaggio.
   */
  readonly withTags: boolean;
}

export interface PushDeleteBranchInput {
  readonly name: ReferenceName;
  readonly remote: ReferenceName;
  readonly repository: RepositoryId;
  /**
   * Commit a cui si trovava quando l'utente ha deciso.
   */
  readonly seen: CommitId;
}

export interface PushDeleteTagInput {
  readonly name: ReferenceName;
  /**
   * Se manca è quello a cui invia il branch corrente.
   */
  readonly remote?: string | null;
  readonly repository: RepositoryId;
}

/**
 * Com'è andato l'invio di un branch.
 */
export type PushOutcome =
  | { readonly commits: number | null; readonly kind: 'done'; readonly tags: number; readonly to: RemotePlace }
  | { readonly kind: 'up_to_date'; readonly to: RemotePlace }
  | { readonly difference: RemoteDifference; readonly kind: 'behind' }
  | { readonly choice: UndecidedPlace; readonly kind: 'undecided' }
  | { readonly kind: 'unconfirmed'; readonly remote: Remote }
  | { readonly kind: 'rejected'; readonly output: string }
  | { readonly kind: 'refused'; readonly output: string };

export interface PushOverwriteInput {
  /**
   * Branch locale.
   */
  readonly branch: ReferenceName;
  /**
   * Nome del branch nel remoto.
   */
  readonly name: ReferenceName;
  readonly remote: string;
  readonly repository: RepositoryId;
  /**
   * Commit a cui si trovava quando l'utente ha deciso. Se nel frattempo è cambiato, non si sovrascrive nulla.
   */
  readonly seen: CommitId;
}

export interface PushPublishInput {
  /**
   * Nome del branch nel remoto. Può esserci già: allora riceve solo i commit che gli mancano.
   */
  readonly name: ReferenceName;
  readonly remote: string;
  readonly repository: RepositoryId;
}

export interface PushReadDeletedInput {
  readonly name: ReferenceName;
  readonly remote: ReferenceName;
  readonly repository: RepositoryId;
}

export interface PushReadOverwrittenInput {
  readonly repository: RepositoryId;
}

export interface PushTagInput {
  readonly name: ReferenceName;
  /**
   * Se manca è quello a cui invia il branch corrente.
   */
  readonly remote?: string | null;
  readonly repository: RepositoryId;
}

export interface PutAside {
  /**
   * File di cui una copia è nel cestino: contengono qualcosa che git non registra, e che nello stash non c'è.
   */
  readonly keptInTrash: ReadonlyArray<string>;
}

/**
 * I testi li decide chi fa la domanda: anche un server, o il repository.
 */
export type QuestionAbout =
  | { readonly canBeKept: boolean; readonly isExposed: boolean; readonly kind: 'account'; readonly server: string; readonly user: string | null }
  | { readonly key: string; readonly kind: 'passphrase' }
  | { readonly fingerprint: string; readonly kind: 'unknown_server'; readonly server: string }
  | { readonly kind: 'other'; readonly text: string };

/**
 * Risposta dell'utente.
 */
export type QuestionAnswer =
  | { readonly isKept: boolean; readonly kind: 'account'; readonly password: SecretText; readonly user: string }
  | { readonly kind: 'text'; readonly text: SecretText }
  | { readonly kind: 'confirmed' }
  | { readonly kind: 'refused' };

export interface ReadPicture {
  /**
   * In base64.
   */
  readonly content: string;
  readonly kind: PictureKind;
}

export interface ReadRequest {
  /**
   * Branch locale in cui la si prova. Può non esserci ancora.
   */
  readonly localBranch: ReferenceName;
  readonly request: ChangeRequest;
}

export interface RebaseStartInput {
  /**
   * Che cosa fare se delle modifiche locali sono d'intralcio.
   */
  readonly localChanges: LocalChanges;
  readonly onto: AnyBranch;
  readonly repository: RepositoryId;
}

/**
 * Repository aperto di recente.
 */
export interface RecentRepository {
  readonly name: string;
  /**
   * Secondi dal 1970.
   */
  readonly openedAt: number;
  /**
   * Cartella con cui riaprirlo.
   */
  readonly path: string;
}

/**
 * Nome di un branch o di un tag che git accetta. Non può sembrare un'opzione.
 *
 * Le regole sono in <https://git-scm.com/docs/git-check-ref-format>.
 */
export type ReferenceName = string;

/**
 * Tutto ciò che in un repository dà un nome a un commit.
 */
export interface References {
  readonly branches: ReadonlyArray<LocalBranch>;
  readonly head: Head;
  readonly remoteBranches: ReadonlyArray<RemoteBranch>;
  /**
   * Dalla più recente.
   */
  readonly stashes: ReadonlyArray<Stash>;
  readonly tags: ReadonlyArray<Tag>;
  /**
   * Tutte le cartelle di lavoro, compresa quella aperta. Vuoto se è l'unica.
   */
  readonly workTrees: ReadonlyArray<LinkedWorkTree>;
}

export interface RefsDistancesInput {
  readonly repository: RepositoryId;
}

export interface RefsKnownInput {
  readonly repository: RepositoryId;
}

export interface RefsListInput {
  readonly repository: RepositoryId;
}

export interface RefsRelationInput {
  readonly branch: AnyBranch;
  readonly repository: RepositoryId;
}

/**
 * Un remoto, com'è scritto nella configurazione. Gli indirizzi non contengono mai password.
 */
export interface Remote {
  readonly name: string;
  /**
   * Dove si invia. Di solito è lo stesso indirizzo, ma può essere un altro, o più di uno: git invia a tutti.
   */
  readonly sendsTo: ReadonlyArray<string>;
  /**
   * Vero per una copia speculare: scaricando cambiano anche i branch o i tag dell'utente.
   */
  readonly updatesBranches: boolean;
  /**
   * Da dove si riceve.
   */
  readonly url: string;
}

export interface RemoteAddInput {
  readonly address: string;
  readonly name: ReferenceName;
  readonly repository: RepositoryId;
}

/**
 * Indirizzo di un repository, come `https://github.com/team/app.git`, `git@github.com:team/app.git` o una cartella.
 *
 * Non può sembrare un'opzione, e non può essere un comando: git ne avvierebbe uno per `ext::sh -c …`. Può contenere
 * una password, quindi non si mostra e non finisce nei log.
 */
export type RemoteAddress = string;

export interface RemoteBranch {
  readonly commit: CommitId;
  /**
   * Nome senza quello del remoto.
   */
  readonly name: string;
  readonly remote: string;
}

export interface RemoteChangeUrlInput {
  readonly address: string;
  readonly name: ReferenceName;
  readonly repository: RepositoryId;
}

export interface RemoteConfirmInput {
  readonly name: ReferenceName;
  readonly repository: RepositoryId;
  /**
   * Gli indirizzi mostrati all'utente, come li ha descritti `remote.list`.
   */
  readonly sendsTo: ReadonlyArray<string>;
}

/**
 * Com'è andata l'eliminazione.
 */
export type RemoteDeletion =
  | { readonly kind: 'done' }
  | { readonly kind: 'already_gone' }
  | { readonly kind: 'changed' }
  | { readonly kind: 'unconfirmed'; readonly remote: Remote }
  | { readonly kind: 'rejected'; readonly output: string }
  | { readonly kind: 'refused'; readonly output: string };

/**
 * Che cosa c'è nel remoto, e manca nel branch che andrebbe al suo posto.
 */
export interface RemoteDifference {
  /**
   * Branch locale.
   */
  readonly branch: string;
  /**
   * Dove si trova il branch remoto.
   */
  readonly commit: CommitId;
  /**
   * Vero se sono le versioni di prima di commit dell'utente, che qui li ha riscritti: unendoli tornerebbero doppi.
   */
  readonly isOwnRewrite: boolean;
  readonly missing: MissingCommits;
  readonly to: RemotePlace;
}

export interface RemoteFetchInput {
  /**
   * Vero se non l'ha chiesto l'utente: allora non fa domande, e solo dove lui ha già usato il remoto.
   */
  readonly isAutomatic: boolean;
  /**
   * Se manca è quello con cui lavora il branch corrente.
   */
  readonly remote?: string | null;
  readonly repository: RepositoryId;
}

export interface RemoteListInput {
  readonly repository: RepositoryId;
}

/**
 * Branch in un remoto.
 */
export interface RemotePlace {
  /**
   * Nome senza quello del remoto.
   */
  readonly name: ReferenceName;
  readonly remote: string;
}

export interface RemoteRemoveInput {
  readonly name: ReferenceName;
  readonly repository: RepositoryId;
}

export interface RemoteRenameInput {
  readonly name: ReferenceName;
  readonly newName: ReferenceName;
  readonly repository: RepositoryId;
}

export interface RepoCloneInput {
  readonly address: RemoteAddress;
  /**
   * Percorso completo della cartella da creare. Può esserci già, se è vuota.
   */
  readonly folder: string;
}

export interface RepoDistrustInput {
  readonly repository: RepositoryId;
}

export interface RepoForgetInput {
  /**
   * Percorso, come compare nell'elenco.
   */
  readonly path: string;
}

export interface RepoOpenInput {
  /**
   * Percorso completo della cartella del repository o di una sua sottocartella.
   */
  readonly path: string;
}

export interface RepoProgramsInput {
  /**
   * Percorsi relativi alla radice, per sapere se passano da un filtro. Contano solo i primi mille.
   */
  readonly paths: ReadonlyArray<string>;
  readonly repository: RepositoryId;
}

export type RepoRecentInput = Record<string, never>;

export interface RepoStatusInput {
  readonly repository: RepositoryId;
}

export interface RepoTrustInput {
  /**
   * Programmi mostrati all'utente, come li ha descritti `repo.programs`.
   */
  readonly programs: ReadonlyArray<Program>;
  readonly repository: RepositoryId;
}

/**
 * Repository riconosciuto sul disco.
 */
export interface Repository {
  readonly id: RepositoryId;
  readonly layout: RepositoryLayout;
  readonly name: string;
}

/**
 * Ciò che può essere cambiato dall'ultimo avviso.
 */
export interface RepositoryChange {
  /**
   * File di lavoro o area di stage.
   */
  readonly files: boolean;
  /**
   * Branch, tag, stash, worktree o commit corrente.
   */
  readonly references: boolean;
}

/**
 * Identificatore di un repository aperto. Per le interfacce è un valore opaco.
 *
 * Deriva dal percorso, quindi resta uguale dopo un riavvio del servizio.
 */
export type RepositoryId = string;

/**
 * Dove stanno i file di lavoro e i dati di git.
 */
export type RepositoryLayout =
  | { readonly gitDir: string; readonly kind: 'bare' }
  | { readonly commonDir: string; readonly gitDir: string; readonly kind: 'work_tree'; readonly workTree: string };

/**
 * Percorso relativo alla radice, con `/` come separatore, che resta di sicuro dentro il repository.
 *
 * Un commit può contenere nomi che non sono file del repository: `..`, oppure su Windows
 * `\\server\cartella`. Usarli sul disco porterebbe altrove, fino a contattare quel server.
 */
export type RepositoryPath = string;

/**
 * Identifica una richiesta nei log e nei messaggi mostrati all'utente.
 */
export type RequestId = string;

/**
 * Da che progetto arriva una richiesta.
 */
export type RequestSource =
  | { readonly kind: 'same_project' }
  | { readonly kind: 'fork'; readonly project: ProjectPath }
  | { readonly kind: 'unknown' };

/**
 * Che fine ha fatto una richiesta.
 */
export type RequestState =
  | 'open' | 'merged'
  | 'closed';

/**
 * Ciò che serve sapere di un progetto per aprirci una richiesta.
 */
export interface RequestTarget {
  /**
   * Possono essercene altri.
   */
  readonly branches: ReadonlyArray<ReferenceName>;
  /**
   * A chi si può chiedere una revisione. Nessuno, se chi guarda non può chiederla.
   */
  readonly reviewers: ReadonlyArray<Person>;
  /**
   * Branch in cui di solito si uniscono. Manca se il progetto è vuoto.
   */
  readonly usual: ReferenceName | null;
}

/**
 * Come è stato risolto un conflitto.
 */
export type Resolution =
  | 'theirs'
  | 'ours'
  | 'edited';

/**
 * Conflitto già risolto.
 */
export interface ResolvedConflict {
  readonly path: string;
  readonly resolution: Resolution;
}

/**
 * Che cosa pensa qualcuno di una richiesta.
 */
export interface Review {
  /**
   * Vero se è di chi guarda.
   */
  readonly isOwn: boolean;
  readonly opinion: Opinion;
  readonly reviewer: Reviewer;
  /**
   * Vuoto se non ha scritto nulla.
   */
  readonly text: string;
}

export type Reviewer =
  | { readonly kind: 'person'; readonly person: Person }
  | { readonly kind: 'team'; readonly name: string };

export type RowKind =
  | 'commit'
  | 'merge'
  | 'stash';

/**
 * Testo che non deve comparire nei log.
 */
export type SecretText = string;

/**
 * Indirizzo da cui comincia un servizio, come `https://gitlab.com` o `https://example.com/gitlab`. Non finisce mai con
 * una barra, e non contiene account.
 *
 * È sempre `https`: ci passa un token. Fa eccezione questo stesso computer, da cui non esce nulla.
 */
export type ServerAddress = string;

/**
 * Codice da scrivere sul sito per collegare un account.
 */
export interface SignInOffer {
  readonly code: string;
  readonly service: HostingService;
}

/**
 * Com'è andato un accesso.
 */
export type SignInOutcome =
  | { readonly account: ConnectedAccount; readonly kind: 'connected' }
  | { readonly kind: 'refused' }
  | { readonly kind: 'expired' }
  | { readonly kind: 'interrupted' };

/**
 * Chi e quando.
 */
export interface Signature {
  /**
   * Secondi dal 1970.
   */
  readonly at: number;
  readonly email: string;
  readonly name: string;
}

/**
 * Da dove cominciare a contare.
 */
export type Since =
  | { readonly commit: CommitId; readonly kind: 'commit' }
  | { readonly branch: AnyBranch; readonly kind: 'branch' };

export interface StageFilesInput {
  /**
   * Anche nuovi o eliminati.
   */
  readonly files: ChosenFiles;
  readonly repository: RepositoryId;
}

export interface StageLinesInput {
  readonly lines: ChosenLines;
  readonly path: RepositoryPath;
  readonly repository: RepositoryId;
  /**
   * Differenza in cui sono state scelte.
   */
  readonly version: DifferenceVersion;
}

/**
 * Modifiche messe da parte.
 */
export interface Stash {
  /**
   * Commit su cui si lavorava in quel momento.
   */
  readonly base: CommitId;
  readonly commit: CommitId;
  /**
   * Secondi dal 1970.
   */
  readonly createdAt: number;
  readonly message: string;
}

export interface StashApplyInput {
  readonly repository: RepositoryId;
  /**
   * Commit in cui git conserva le modifiche.
   */
  readonly stash: CommitId;
}

export interface StashDropInput {
  readonly repository: RepositoryId;
  /**
   * Commit in cui git conserva le modifiche.
   */
  readonly stash: CommitId;
}

export interface StashPopInput {
  readonly repository: RepositoryId;
  /**
   * Commit in cui git conserva le modifiche.
   */
  readonly stash: CommitId;
}

export interface StashPushInput {
  /**
   * Per ritrovarle nell'elenco. Se manca, git ne scrive una con il branch e l'ultimo commit.
   */
  readonly message?: CommitMessage | null;
  readonly repository: RepositoryId;
}

export interface Tag {
  readonly commit: CommitId;
  readonly name: string;
}

export interface TagCreateInput {
  readonly commit: CommitId;
  /**
   * Con un messaggio git ricorda anche chi lo ha creato, e quando.
   */
  readonly message?: CommitMessage | null;
  readonly name: ReferenceName;
  readonly repository: RepositoryId;
}

export interface TagDeleteInput {
  readonly name: ReferenceName;
  readonly repository: RepositoryId;
}

/**
 * Com'è andato l'invio di un tag.
 */
export type TagPushOutcome =
  | { readonly kind: 'done'; readonly remote: string }
  | { readonly kind: 'up_to_date'; readonly remote: string }
  | { readonly kind: 'taken'; readonly remote: string }
  | { readonly kind: 'unconfirmed'; readonly remote: Remote }
  | { readonly kind: 'rejected'; readonly output: string }
  | { readonly kind: 'refused'; readonly output: string };

export type TextEncoding =
  | 'utf-8'
  | 'windows-1252';

/**
 * A che punto è.
 */
export interface Transfer {
  /**
   * Dati già passati, all'incirca.
   */
  readonly bytes: number | null;
  /**
   * Manca finché non si sa quanto lavoro c'è. Conta gli oggetti: uno solo può essere un file enorme.
   */
  readonly percent: number | null;
  readonly phase: TransferPhase;
}

export type TransferPhase =
  | 'preparing'
  | 'moving'
  | 'assembling'
  | 'writing_files'
  | 'joining';

/**
 * Com'è andata, e in che branch ci si trova.
 */
export interface Tried {
  readonly branch: ReferenceName;
  /**
   * Commit del branch che la richiesta non contiene: li ha aggiunti l'utente, o chi l'ha aperta li ha tolti.
   */
  readonly otherCommits: number;
  readonly outcome: ChangeOutcome;
}

/**
 * Un branch mai inviato, o che ne segue uno con un altro nome.
 */
export interface UndecidedPlace {
  readonly branch: string;
  /**
   * Da dove riceve, se si chiama in un altro modo.
   */
  readonly followed: RemotePlace | null;
  /**
   * Quello proposto.
   */
  readonly remote: string | null;
  /**
   * Nomi dei remoti fra cui scegliere.
   */
  readonly remotes: ReadonlyArray<string>;
}

/**
 * L'interfaccia ne ricava una frase nella lingua dell'utente.
 */
export type UndoLabel =
  | { readonly kind: 'commit'; readonly subject: string }
  | { readonly kind: 'amend'; readonly subject: string }
  | { readonly files: number; readonly kind: 'discard' }
  | { readonly kind: 'discard_lines'; readonly lines: number }
  | { readonly kind: 'branch_created'; readonly name: string }
  | { readonly kind: 'switched'; readonly to: string }
  | { readonly from: string; readonly kind: 'branch_renamed'; readonly to: string }
  | { readonly kind: 'branch_deleted'; readonly name: string }
  | { readonly kind: 'tag_created'; readonly name: string }
  | { readonly kind: 'tag_deleted'; readonly name: string }
  | { readonly kind: 'stashed' }
  | { readonly kind: 'stash_applied' }
  | { readonly kind: 'stash_popped' }
  | { readonly kind: 'stash_dropped' }
  | { readonly folder: string; readonly kind: 'work_tree_added' }
  | { readonly folder: string; readonly kind: 'work_tree_removed' }
  | { readonly from: string; readonly kind: 'merged' }
  | { readonly kind: 'fast_forwarded'; readonly to: string }
  | { readonly from: string; readonly kind: 'pulled' }
  | { readonly kind: 'rebased'; readonly onto: string }
  | { readonly kind: 'cherry_picked'; readonly subject: string }
  | { readonly kind: 'reverted'; readonly subject: string }
  | { readonly kind: 'reset'; readonly to: string }
  | { readonly kind: 'remote_added'; readonly name: string }
  | { readonly from: string; readonly kind: 'remote_renamed'; readonly to: string }
  | { readonly kind: 'remote_moved'; readonly name: string }
  | { readonly kind: 'remote_removed'; readonly name: string }
  | { readonly kind: 'followed'; readonly name: string }
  | { readonly kind: 'conflict_resolved'; readonly path: string }
  | { readonly kind: 'conflict_reopened'; readonly path: string };

export interface UndoLastInput {
  readonly repository: RepositoryId;
  /**
   * Numero della modifica da annullare, come lo dà `undo.next`. Se nel frattempo ce n'è stata un'altra non
   * si annulla nulla.
   */
  readonly step: number;
}

export interface UndoNextInput {
  readonly repository: RepositoryId;
}

/**
 * Modifica annullata.
 */
export interface Undone {
  /**
   * Vero se ciò che l'utente aveva scritto per risolvere dei conflitti è ora in uno stash.
   */
  readonly areChoicesStashed: boolean;
  readonly change: UndoLabel;
  /**
   * File di cui la versione di prima è nel cestino: conteneva qualcosa che git non registra.
   */
  readonly keptInTrash: ReadonlyArray<string>;
  /**
   * Messaggio del commit annullato, per poterlo riprendere.
   */
  readonly message: CommitMessage | null;
}

export interface UnstageFilesInput {
  /**
   * Di un file rinominato vanno indicati entrambi i nomi.
   */
  readonly files: ChosenFiles;
  readonly repository: RepositoryId;
}

export interface UnstageLinesInput {
  readonly lines: ChosenLines;
  readonly path: RepositoryPath;
  /**
   * Nome di prima, se è stato rinominato.
   */
  readonly previousPath?: RepositoryPath | null;
  readonly repository: RepositoryId;
  /**
   * Differenza in cui sono state scelte.
   */
  readonly version: DifferenceVersion;
}

/**
 * Branch remoto seguito da quello corrente.
 */
export type Upstream =
  | { readonly ahead: number; readonly behind: number; readonly kind: 'tracked'; readonly name: string }
  | { readonly kind: 'gone'; readonly name: string };

/**
 * Che cosa dice chi rivede una richiesta.
 */
export type Verdict =
  | 'approve' | 'request_changes'
  | 'comment';

export interface WaitingForgetInput {
  readonly repository: RepositoryId;
  readonly stash: CommitId;
}

export interface WaitingReadInput {
  readonly repository: RepositoryId;
}

/**
 * Stash con delle modifiche che Talea ha messo da parte. Di ogni tipo il più recente.
 */
export interface WaitingStashes {
  /**
   * Non le rimetterà a posto nessuno: l'operazione che aspettavano non è più in pausa. Si riprendono con
   * `stash.pop`.
   */
  readonly leftBehind: CommitId | null;
  /**
   * Torneranno da sole, alla fine dell'operazione in pausa.
   */
  readonly returning: CommitId | null;
}

/**
 * Perché di un file in conflitto si può scegliere solo una versione intera.
 */
export type WholeReason =
  | 'binary' | 'too_large'
  | 'removed'
  | 'not_a_file'
  | 'pointer'
  | 'kept_whole';

/**
 * Per git un branch è un file con il suo nome.
 */
export type WhyLeftOut =
  | { readonly kind: 'not_allowed' }
  | { readonly kind: 'too_long' }
  | { readonly kind: 'not_written' }
  | { readonly kind: 'same_file'; readonly other: string }
  | { readonly followed: string; readonly kind: 'in_place_of' };

/**
 * Differenze fra ultimo commit, stage e cartella di lavoro.
 *
 * Un file con modifiche sia in stage sia fuori compare in entrambi gli elenchi, come nella
 * schermata di commit.
 */
export interface WorkTreeStatus {
  readonly conflicted: ReadonlyArray<ConflictedFile>;
  readonly head: Head;
  /**
   * Merge, rebase o altro che aspetta l'utente.
   */
  readonly paused: PausedOperation | null;
  /**
   * Conflitti già risolti, finché l'operazione che li ha creati è in pausa o ne restano altri.
   */
  readonly resolved: ReadonlyArray<ResolvedConflict>;
  readonly staged: ReadonlyArray<FileChange>;
  readonly stashCount: number;
  readonly unstaged: ReadonlyArray<FileChange>;
  readonly untracked: ReadonlyArray<string>;
  /**
   * Branch remoto seguito, se configurato.
   */
  readonly upstream: Upstream | null;
}

export interface WorktreeAddInput {
  /**
   * Branch da aprire. Da quello di un remoto ne nasce uno locale che lo segue.
   */
  readonly branch: AnyBranch;
  /**
   * Percorso completo della cartella da creare. Quella che la contiene deve esistere.
   */
  readonly folder: string;
  readonly repository: RepositoryId;
}

export interface WorktreeRemoveInput {
  /**
   * Percorso come compare nell'elenco dei riferimenti.
   */
  readonly folder: string;
  readonly repository: RepositoryId;
}

/** Input e output di ogni operazione, per nome. */
export interface Operations {
  readonly 'account.await': { readonly input: AccountAwaitInput; readonly output: SignInOutcome };
  readonly 'account.connect': { readonly input: AccountConnectInput; readonly output: SignInOffer };
  readonly 'account.connect_with_token': { readonly input: AccountConnectWithTokenInput; readonly output: ConnectedAccount };
  readonly 'account.disconnect': { readonly input: AccountDisconnectInput; readonly output: null };
  readonly 'account.interrupt': { readonly input: AccountInterruptInput; readonly output: null };
  readonly 'account.list': { readonly input: AccountListInput; readonly output: ReadonlyArray<ConnectedAccount> };
  readonly 'change_request.check_out': { readonly input: ChangeRequestCheckOutInput; readonly output: Tried };
  readonly 'change_request.create': { readonly input: ChangeRequestCreateInput; readonly output: CreatedRequest };
  readonly 'change_request.fetch': { readonly input: ChangeRequestFetchInput; readonly output: FetchedRequest };
  readonly 'change_request.list': { readonly input: ChangeRequestListInput; readonly output: OpenRequests };
  readonly 'change_request.mark_ready': { readonly input: ChangeRequestMarkReadyInput; readonly output: null };
  readonly 'change_request.merge': { readonly input: ChangeRequestMergeInput; readonly output: null };
  readonly 'change_request.propose': { readonly input: ChangeRequestProposeInput; readonly output: Proposal };
  readonly 'change_request.read': { readonly input: ChangeRequestReadInput; readonly output: ReadRequest };
  readonly 'change_request.read_target': { readonly input: ChangeRequestReadTargetInput; readonly output: RequestTarget };
  readonly 'change_request.review': { readonly input: ChangeRequestReviewInput; readonly output: null };
  readonly 'page.open': { readonly input: PageOpenInput; readonly output: null };
  readonly 'picture.of_authors': { readonly input: PictureOfAuthorsInput; readonly output: ReadonlyArray<CommitPicture> | null };
  readonly 'picture.read': { readonly input: PictureReadInput; readonly output: ReadPicture };
  readonly 'project.list': { readonly input: ProjectListInput; readonly output: ProjectPage };
  readonly 'app.info': { readonly input: AppInfoInput; readonly output: AppInfo };
  readonly 'branch.create': { readonly input: BranchCreateInput; readonly output: ChangeOutcome };
  readonly 'branch.delete': { readonly input: BranchDeleteInput; readonly output: BranchDeletion };
  readonly 'branch.delete_unmerged': { readonly input: BranchDeleteUnmergedInput; readonly output: null };
  readonly 'branch.follow': { readonly input: BranchFollowInput; readonly output: null };
  readonly 'branch.rename': { readonly input: BranchRenameInput; readonly output: null };
  readonly 'branch.reset': { readonly input: BranchResetInput; readonly output: null };
  readonly 'branch.reset_hard': { readonly input: BranchResetHardInput; readonly output: HardReset };
  readonly 'branch.switch': { readonly input: BranchSwitchInput; readonly output: ChangeOutcome };
  readonly 'branch.track': { readonly input: BranchTrackInput; readonly output: ChangeOutcome };
  readonly 'commands.read': { readonly input: CommandsReadInput; readonly output: CommandNews };
  readonly 'commit.amend': { readonly input: CommitAmendInput; readonly output: CommitOutcome };
  readonly 'commit.cherry_pick': { readonly input: CommitCherryPickInput; readonly output: ChangeOutcome };
  readonly 'commit.create': { readonly input: CommitCreateInput; readonly output: CommitOutcome };
  readonly 'commit.files': { readonly input: CommitFilesInput; readonly output: ReadonlyArray<FileChange> };
  readonly 'commit.interrupt': { readonly input: CommitInterruptInput; readonly output: null };
  readonly 'commit.line_counts': { readonly input: CommitLineCountsInput; readonly output: ReadonlyArray<LineCount> };
  readonly 'commit.revert': { readonly input: CommitRevertInput; readonly output: ChangeOutcome };
  readonly 'commit.show': { readonly input: CommitShowInput; readonly output: CommitDetails };
  readonly 'conflict.choose': { readonly input: ConflictChooseInput; readonly output: null };
  readonly 'conflict.open_editor': { readonly input: ConflictOpenEditorInput; readonly output: null };
  readonly 'conflict.read': { readonly input: ConflictReadInput; readonly output: ConflictContent };
  readonly 'conflict.reopen': { readonly input: ConflictReopenInput; readonly output: null };
  readonly 'conflict.resolve': { readonly input: ConflictResolveInput; readonly output: null };
  readonly 'conflict.write': { readonly input: ConflictWriteInput; readonly output: null };
  readonly 'diff.commit': { readonly input: DiffCommitInput; readonly output: FileDifference };
  readonly 'diff.conflicted': { readonly input: DiffConflictedInput; readonly output: FileDifference };
  readonly 'diff.staged': { readonly input: DiffStagedInput; readonly output: FileDifference };
  readonly 'diff.unstaged': { readonly input: DiffUnstagedInput; readonly output: FileDifference };
  readonly 'diff.untracked': { readonly input: DiffUntrackedInput; readonly output: FileDifference };
  readonly 'discard.all': { readonly input: DiscardAllInput; readonly output: null };
  readonly 'discard.files': { readonly input: DiscardFilesInput; readonly output: null };
  readonly 'discard.lines': { readonly input: DiscardLinesInput; readonly output: null };
  readonly 'editor.choose': { readonly input: EditorChooseInput; readonly output: null };
  readonly 'editor.list': { readonly input: EditorListInput; readonly output: ReadonlyArray<Editor> };
  readonly 'head.detach': { readonly input: HeadDetachInput; readonly output: ChangeOutcome };
  readonly 'history.authors': { readonly input: HistoryAuthorsInput; readonly output: ReadonlyArray<string> };
  readonly 'history.colors': { readonly input: HistoryColorsInput; readonly output: ReadonlyArray<BranchColor> };
  readonly 'history.find': { readonly input: HistoryFindInput; readonly output: HistoryMatches };
  readonly 'history.locate': { readonly input: HistoryLocateInput; readonly output: HistoryPlace };
  readonly 'history.published': { readonly input: HistoryPublishedInput; readonly output: number };
  readonly 'history.rows': { readonly input: HistoryRowsInput; readonly output: HistoryRows };
  readonly 'identity.read': { readonly input: IdentityReadInput; readonly output: KnownIdentity };
  readonly 'identity.save': { readonly input: IdentitySaveInput; readonly output: null };
  readonly 'merge.fast_forward': { readonly input: MergeFastForwardInput; readonly output: ChangeOutcome };
  readonly 'merge.start': { readonly input: MergeStartInput; readonly output: ChangeOutcome };
  readonly 'network.answer': { readonly input: NetworkAnswerInput; readonly output: boolean };
  readonly 'network.interrupt': { readonly input: NetworkInterruptInput; readonly output: null };
  readonly 'network.read': { readonly input: NetworkReadInput; readonly output: NetworkActivity | null };
  readonly 'paused.abort': { readonly input: PausedAbortInput; readonly output: Abandonment };
  readonly 'paused.continue': { readonly input: PausedContinueInput; readonly output: ChangeOutcome };
  readonly 'paused.skip': { readonly input: PausedSkipInput; readonly output: ChangeOutcome };
  readonly 'pull.merge': { readonly input: PullMergeInput; readonly output: PullOutcome };
  readonly 'pull.rebase': { readonly input: PullRebaseInput; readonly output: PullOutcome };
  readonly 'pull.start': { readonly input: PullStartInput; readonly output: PullOutcome };
  readonly 'push.branch': { readonly input: PushBranchInput; readonly output: PushOutcome };
  readonly 'push.publish': { readonly input: PushPublishInput; readonly output: PushOutcome };
  readonly 'push.tag': { readonly input: PushTagInput; readonly output: TagPushOutcome };
  readonly 'push.read_overwritten': { readonly input: PushReadOverwrittenInput; readonly output: OverwriteForecast };
  readonly 'push.overwrite': { readonly input: PushOverwriteInput; readonly output: PushOutcome };
  readonly 'push.read_deleted': { readonly input: PushReadDeletedInput; readonly output: DeletedBranch };
  readonly 'push.delete_branch': { readonly input: PushDeleteBranchInput; readonly output: RemoteDeletion };
  readonly 'push.delete_tag': { readonly input: PushDeleteTagInput; readonly output: RemoteDeletion };
  readonly 'rebase.start': { readonly input: RebaseStartInput; readonly output: ChangeOutcome };
  readonly 'refs.distances': { readonly input: RefsDistancesInput; readonly output: ReadonlyArray<BranchDistance> };
  readonly 'refs.known': { readonly input: RefsKnownInput; readonly output: References };
  readonly 'refs.list': { readonly input: RefsListInput; readonly output: References };
  readonly 'refs.relation': { readonly input: RefsRelationInput; readonly output: BranchRelation | null };
  readonly 'remote.add': { readonly input: RemoteAddInput; readonly output: null };
  readonly 'remote.change_url': { readonly input: RemoteChangeUrlInput; readonly output: null };
  readonly 'remote.confirm': { readonly input: RemoteConfirmInput; readonly output: null };
  readonly 'remote.fetch': { readonly input: RemoteFetchInput; readonly output: FetchOutcome };
  readonly 'remote.list': { readonly input: RemoteListInput; readonly output: KnownRemotes };
  readonly 'remote.remove': { readonly input: RemoteRemoveInput; readonly output: null };
  readonly 'remote.rename': { readonly input: RemoteRenameInput; readonly output: null };
  readonly 'repo.distrust': { readonly input: RepoDistrustInput; readonly output: null };
  readonly 'repo.forget': { readonly input: RepoForgetInput; readonly output: null };
  readonly 'repo.open': { readonly input: RepoOpenInput; readonly output: Repository };
  readonly 'repo.clone': { readonly input: RepoCloneInput; readonly output: Cloned };
  readonly 'repo.programs': { readonly input: RepoProgramsInput; readonly output: ProgramUse };
  readonly 'repo.recent': { readonly input: RepoRecentInput; readonly output: ReadonlyArray<RecentRepository> };
  readonly 'repo.status': { readonly input: RepoStatusInput; readonly output: WorkTreeStatus };
  readonly 'repo.trust': { readonly input: RepoTrustInput; readonly output: null };
  readonly 'stage.files': { readonly input: StageFilesInput; readonly output: null };
  readonly 'stage.lines': { readonly input: StageLinesInput; readonly output: null };
  readonly 'stash.apply': { readonly input: StashApplyInput; readonly output: ChangeOutcome };
  readonly 'stash.drop': { readonly input: StashDropInput; readonly output: null };
  readonly 'stash.pop': { readonly input: StashPopInput; readonly output: ChangeOutcome };
  readonly 'stash.push': { readonly input: StashPushInput; readonly output: PutAside };
  readonly 'tag.create': { readonly input: TagCreateInput; readonly output: null };
  readonly 'tag.delete': { readonly input: TagDeleteInput; readonly output: null };
  readonly 'undo.last': { readonly input: UndoLastInput; readonly output: Undone };
  readonly 'undo.next': { readonly input: UndoNextInput; readonly output: NextUndo | null };
  readonly 'unstage.files': { readonly input: UnstageFilesInput; readonly output: null };
  readonly 'unstage.lines': { readonly input: UnstageLinesInput; readonly output: null };
  readonly 'waiting.forget': { readonly input: WaitingForgetInput; readonly output: null };
  readonly 'waiting.read': { readonly input: WaitingReadInput; readonly output: WaitingStashes };
  readonly 'worktree.add': { readonly input: WorktreeAddInput; readonly output: null };
  readonly 'worktree.remove': { readonly input: WorktreeRemoveInput; readonly output: null };
}

/** Operazioni che possono cambiare qualcosa. */
export type ChangingOperation =
  | 'account.await'
  | 'account.connect'
  | 'account.connect_with_token'
  | 'account.disconnect'
  | 'account.interrupt'
  | 'change_request.check_out'
  | 'change_request.create'
  | 'change_request.fetch'
  | 'change_request.mark_ready'
  | 'change_request.merge'
  | 'change_request.review'
  | 'page.open'
  | 'branch.create'
  | 'branch.delete'
  | 'branch.delete_unmerged'
  | 'branch.follow'
  | 'branch.rename'
  | 'branch.reset'
  | 'branch.reset_hard'
  | 'branch.switch'
  | 'branch.track'
  | 'commit.amend'
  | 'commit.cherry_pick'
  | 'commit.create'
  | 'commit.interrupt'
  | 'commit.revert'
  | 'conflict.choose'
  | 'conflict.open_editor'
  | 'conflict.reopen'
  | 'conflict.resolve'
  | 'conflict.write'
  | 'discard.all'
  | 'discard.files'
  | 'discard.lines'
  | 'editor.choose'
  | 'head.detach'
  | 'identity.save'
  | 'merge.fast_forward'
  | 'merge.start'
  | 'network.answer'
  | 'network.interrupt'
  | 'paused.abort'
  | 'paused.continue'
  | 'paused.skip'
  | 'pull.merge'
  | 'pull.rebase'
  | 'pull.start'
  | 'push.branch'
  | 'push.publish'
  | 'push.tag'
  | 'push.overwrite'
  | 'push.delete_branch'
  | 'push.delete_tag'
  | 'rebase.start'
  | 'remote.add'
  | 'remote.change_url'
  | 'remote.confirm'
  | 'remote.fetch'
  | 'remote.remove'
  | 'remote.rename'
  | 'repo.distrust'
  | 'repo.forget'
  | 'repo.clone'
  | 'repo.trust'
  | 'stage.files'
  | 'stage.lines'
  | 'stash.apply'
  | 'stash.drop'
  | 'stash.pop'
  | 'stash.push'
  | 'tag.create'
  | 'tag.delete'
  | 'undo.last'
  | 'unstage.files'
  | 'unstage.lines'
  | 'waiting.forget'
  | 'worktree.add'
  | 'worktree.remove';

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function isAbandonment(value: unknown): value is Abandonment {
  return ((isRecord(value) &&
    typeof value.areChoicesStashed === 'boolean' &&
    Array.isArray(value.filesLeftBehind) && value.filesLeftBehind.every((item: unknown) => typeof item === 'string') &&
    typeof value.isBranchBack === 'boolean' &&
    typeof value.isWorkStashed === 'boolean' &&
    Array.isArray(value.keptInTrash) && value.keptInTrash.every((item: unknown) => typeof item === 'string') &&
    value.kind === 'done' &&
    typeof value.strayCommits === 'number') ||
    (isRecord(value) &&
    Array.isArray(value.files) && value.files.every((item: unknown) => typeof item === 'string') &&
    value.kind === 'blocked'));
}

export function isAccountState(value: unknown): value is AccountState {
  return ((((value === 'valid'))) ||
    (value === 'until_closed') ||
    (value === 'not_accepted'));
}

export function isAnyBranch(value: unknown): value is AnyBranch {
  return ((isRecord(value) &&
    value.kind === 'local' &&
    isReferenceName(value.name)) ||
    (isRecord(value) &&
    value.kind === 'remote' &&
    isReferenceName(value.name) &&
    isReferenceName(value.remote)));
}

export function isAppError(value: unknown): value is AppError {
  return isRecord(value) &&
    isErrorCode(value.code) &&
    typeof value.detail === 'string' &&
    isRequestId(value.requestId);
}

export function isAppInfo(value: unknown): value is AppInfo {
  return isRecord(value) &&
    isGitInfo(value.git) &&
    typeof value.name === 'string' &&
    typeof value.version === 'string';
}

export function isBranchColor(value: unknown): value is BranchColor {
  return isRecord(value) &&
    typeof value.branch === 'string' &&
    typeof value.color === 'number';
}

export function isBranchDeletion(value: unknown): value is BranchDeletion {
  return ((isRecord(value) &&
    value.kind === 'deleted') ||
    (isRecord(value) &&
    typeof value.commits === 'number' &&
    value.kind === 'unmerged'));
}

export function isBranchDistance(value: unknown): value is BranchDistance {
  return isRecord(value) &&
    typeof value.ahead === 'number' &&
    typeof value.behind === 'number' &&
    typeof value.branch === 'string';
}

export function isBranchRelation(value: unknown): value is BranchRelation {
  return isRecord(value) &&
    typeof value.ahead === 'number' &&
    typeof value.behind === 'number';
}

export function isChangeKind(value: unknown): value is ChangeKind {
  return ((isRecord(value) &&
    value.kind === 'added') ||
    (isRecord(value) &&
    value.kind === 'modified') ||
    (isRecord(value) &&
    value.kind === 'deleted') ||
    (isRecord(value) &&
    value.kind === 'type_changed') ||
    (isRecord(value) &&
    typeof value.from === 'string' &&
    value.kind === 'renamed') ||
    (isRecord(value) &&
    typeof value.from === 'string' &&
    value.kind === 'copied'));
}

export function isChangeOutcome(value: unknown): value is ChangeOutcome {
  return ((isRecord(value) &&
    typeof value.isWorkStashed === 'boolean' &&
    Array.isArray(value.keptInTrash) && value.keptInTrash.every((item: unknown) => typeof item === 'string') &&
    value.kind === 'done' &&
    typeof value.strayCommits === 'number') ||
    (isRecord(value) &&
    value.kind === 'unchanged') ||
    (isRecord(value) &&
    Array.isArray(value.files) && value.files.every((item: unknown) => typeof item === 'string') &&
    value.kind === 'blocked') ||
    (isRecord(value) &&
    value.kind === 'conflicts') ||
    (isRecord(value) &&
    value.kind === 'paused') ||
    (isRecord(value) &&
    value.kind === 'refused' &&
    typeof value.output === 'string'));
}

export function isChangeRequest(value: unknown): value is ChangeRequest {
  return isRecord(value) &&
    isCommitId(value.base) &&
    typeof value.body === 'string' &&
    Array.isArray(value.checks) && value.checks.every((item: unknown) => isCheck(item)) &&
    typeof value.comments === 'number' &&
    typeof value.deletesBranch === 'boolean' &&
    typeof value.isOwn === 'boolean' &&
    Array.isArray(value.mergeWays) && value.mergeWays.every((item: unknown) => isMergeWay(item)) &&
    ((isMergeObstacle(value.obstacle)) ||
    (value.obstacle === null)) &&
    Array.isArray(value.reviews) && value.reviews.every((item: unknown) => isReview(item)) &&
    isRequestState(value.state) &&
    isChangeRequestSummary(value.summary);
}

export function isChangeRequestSummary(value: unknown): value is ChangeRequestSummary {
  return isRecord(value) &&
    ((isPerson(value.author)) ||
    (value.author === null)) &&
    isReferenceName(value.branch) &&
    isChecksState(value.checks) &&
    ((typeof value.createdAt === 'number') ||
    (value.createdAt === null)) &&
    isCommitId(value.head) &&
    isReferenceName(value.into) &&
    typeof value.isDraft === 'boolean' &&
    typeof value.isWaitingForMe === 'boolean' &&
    typeof value.number === 'number' &&
    isRequestSource(value.source) &&
    typeof value.title === 'string';
}

export function isChangedLines(value: unknown): value is ChangedLines {
  return isRecord(value) &&
    typeof value.added === 'number' &&
    typeof value.removed === 'number';
}

export function isCheck(value: unknown): value is Check {
  return isRecord(value) &&
    typeof value.name === 'string' &&
    ((typeof value.seconds === 'number') ||
    (value.seconds === null)) &&
    isCheckState(value.state);
}

export function isCheckState(value: unknown): value is CheckState {
  return ((((value === 'running') ||
    (value === 'passed') ||
    (value === 'failed'))) ||
    (value === 'skipped'));
}

export function isChecksState(value: unknown): value is ChecksState {
  return ((((value === 'running') ||
    (value === 'passed') ||
    (value === 'failed'))) ||
    (value === 'none'));
}

export function isCloned(value: unknown): value is Cloned {
  return isRecord(value) &&
    isFirstFiles(value.files) &&
    isRepository(value.repository);
}

export function isCommandEnding(value: unknown): value is CommandEnding {
  return isRecord(value) &&
    typeof value.answer === 'string' &&
    typeof value.elapsedMs === 'number' &&
    isCommandOutcome(value.outcome);
}

export function isCommandNews(value: unknown): value is CommandNews {
  return isRecord(value) &&
    Array.isArray(value.commands) && value.commands.every((item: unknown) => isLoggedCommand(item)) &&
    typeof value.revision === 'number';
}

export function isCommandOutcome(value: unknown): value is CommandOutcome {
  return ((isRecord(value) &&
    ((typeof value.code === 'number') ||
    (value.code === null)) &&
    value.kind === 'exited') ||
    (isRecord(value) &&
    value.kind === 'stopped') ||
    (isRecord(value) &&
    value.kind === 'not_started'));
}

export function isCommitDetails(value: unknown): value is CommitDetails {
  return isRecord(value) &&
    isSignature(value.author) &&
    typeof value.body === 'string' &&
    isSignature(value.committer) &&
    isCommitId(value.id) &&
    Array.isArray(value.parents) && value.parents.every((item: unknown) => isCommitId(item)) &&
    typeof value.subject === 'string';
}

export function isCommitId(value: unknown): value is CommitId {
  return typeof value === 'string';
}

export function isCommitMessage(value: unknown): value is CommitMessage {
  return typeof value === 'string';
}

export function isCommitOutcome(value: unknown): value is CommitOutcome {
  return ((isRecord(value) &&
    isCommitId(value.commit) &&
    value.kind === 'created') ||
    (isRecord(value) &&
    value.kind === 'refused' &&
    typeof value.output === 'string') ||
    (isRecord(value) &&
    value.kind === 'nothing_staged'));
}

export function isCommitPicture(value: unknown): value is CommitPicture {
  return isRecord(value) &&
    isCommitId(value.commit) &&
    ((isPictureId(value.picture)) ||
    (value.picture === null));
}

export function isCommitSummary(value: unknown): value is CommitSummary {
  return isRecord(value) &&
    typeof value.author === 'string' &&
    isCommitId(value.commit) &&
    typeof value.subject === 'string';
}

export function isConflictContent(value: unknown): value is ConflictContent {
  return ((isRecord(value) &&
    isTextEncoding(value.encoding) &&
    typeof value.isWrittenByHand === 'boolean' &&
    value.kind === 'text' &&
    isLineEnding(value.lineEnding) &&
    Array.isArray(value.parts) && value.parts.every((item: unknown) => isConflictPart(item)) &&
    isConflictSource(value.source) &&
    isConflictVersion(value.version)) ||
    (isRecord(value) &&
    isConflictKind(value.conflict) &&
    typeof value.isWrittenByHand === 'boolean' &&
    value.kind === 'whole' &&
    isWholeReason(value.reason)));
}

export function isConflictKind(value: unknown): value is ConflictKind {
  return ((value === 'both_modified') ||
    (value === 'both_added') ||
    (value === 'both_deleted') ||
    (value === 'added_by_us') ||
    (value === 'added_by_them') ||
    (value === 'deleted_by_us') ||
    (value === 'deleted_by_them'));
}

export function isConflictPart(value: unknown): value is ConflictPart {
  return ((isRecord(value) &&
    value.kind === 'same' &&
    Array.isArray(value.lines) && value.lines.every((item: unknown) => typeof item === 'string')) ||
    (isRecord(value) &&
    isConflictSide(value.from) &&
    value.kind === 'joined' &&
    Array.isArray(value.lines) && value.lines.every((item: unknown) => typeof item === 'string') &&
    Array.isArray(value.other) && value.other.every((item: unknown) => typeof item === 'string')) ||
    (isRecord(value) &&
    ((Array.isArray(value.base) && value.base.every((item: unknown) => typeof item === 'string')) ||
    (value.base === null)) &&
    value.kind === 'clash' &&
    Array.isArray(value.ours) && value.ours.every((item: unknown) => typeof item === 'string') &&
    Array.isArray(value.theirs) && value.theirs.every((item: unknown) => typeof item === 'string')));
}

export function isConflictSide(value: unknown): value is ConflictSide {
  return ((value === 'ours') ||
    (value === 'theirs'));
}

export function isConflictSource(value: unknown): value is ConflictSource {
  return typeof value === 'string';
}

export function isConflictVersion(value: unknown): value is ConflictVersion {
  return typeof value === 'string';
}

export function isConflictedFile(value: unknown): value is ConflictedFile {
  return isRecord(value) &&
    isConflictKind(value.conflict) &&
    typeof value.path === 'string';
}

export function isConnectedAccount(value: unknown): value is ConnectedAccount {
  return isRecord(value) &&
    isPerson(value.person) &&
    isServerAddress(value.server) &&
    isHostingService(value.service) &&
    isAccountState(value.state);
}

export function isCreatedRequest(value: unknown): value is CreatedRequest {
  return isRecord(value) &&
    typeof value.areReviewersAsked === 'boolean' &&
    typeof value.number === 'number';
}

export function isDeletedBranch(value: unknown): value is DeletedBranch {
  return isRecord(value) &&
    isCommitId(value.commit) &&
    isMissingCommits(value.onlyThere);
}

export function isDifferencePart(value: unknown): value is DifferencePart {
  return isRecord(value) &&
    isPartKind(value.kind) &&
    Array.isArray(value.lines) && value.lines.every((item: unknown) => typeof item === 'string');
}

export function isDifferenceVersion(value: unknown): value is DifferenceVersion {
  return typeof value === 'string';
}

export function isEdge(value: unknown): value is Edge {
  return isRecord(value) &&
    typeof value.color === 'number' &&
    typeof value.from === 'number' &&
    isEdgeStyle(value.style) &&
    typeof value.to === 'number';
}

export function isEdgeStyle(value: unknown): value is EdgeStyle {
  return ((((value === 'solid'))) ||
    (value === 'dashed'));
}

export function isEditor(value: unknown): value is Editor {
  return isRecord(value) &&
    isKnownEditor(value.id) &&
    typeof value.name === 'string';
}

export function isErrorCode(value: unknown): value is ErrorCode {
  return ((value === 'git_not_found') ||
    (value === 'git_version_unsupported') ||
    (value === 'git_command_failed') ||
    (value === 'git_timed_out') ||
    (value === 'git_output_invalid') ||
    (value === 'path_not_found') ||
    (value === 'repository_not_found') ||
    (value === 'repository_not_open') ||
    (value === 'repository_not_trusted') ||
    (value === 'repository_outside_allowed_roots') ||
    (value === 'repository_without_work_tree') ||
    (value === 'work_tree_elsewhere') ||
    (value === 'git_folder_exposed') ||
    (value === 'repository_not_watchable') ||
    (value === 'repository_busy') ||
    (value === 'files_changed') ||
    (value === 'file_not_writable') ||
    (value === 'file_obstructed') ||
    (value === 'lines_not_selectable') ||
    (value === 'programs_not_trusted') ||
    (value === 'programs_changed') ||
    (value === 'settings_would_change') ||
    (value === 'change_interrupted') ||
    (value === 'identity_unknown') ||
    (value === 'signing_failed') ||
    (value === 'name_taken') ||
    (value === 'name_not_allowed') ||
    (value === 'branch_in_use') ||
    (value === 'files_in_the_way') ||
    (value === 'hidden_changes_in_the_way') ||
    (value === 'local_changes_stashed') ||
    (value === 'local_changes_trashed') ||
    (value === 'folder_not_empty') ||
    (value === 'work_tree_has_changes') ||
    (value === 'operation_paused') ||
    (value === 'nothing_paused') ||
    (value === 'conflicts_left') ||
    (value === 'conflict_markers_left') ||
    (value === 'character_not_allowed') ||
    (value === 'merge_not_started') ||
    (value === 'operation_half_abandoned') ||
    (value === 'cannot_fast_forward') ||
    (value === 'no_commits') ||
    (value === 'editor_unknown') ||
    (value === 'editor_not_started') ||
    (value === 'nothing_to_undo') ||
    (value === 'nothing_to_stash') ||
    (value === 'undo_not_possible') ||
    (value === 'undo_blocked') ||
    (value === 'not_on_branch') ||
    (value === 'no_upstream') ||
    (value === 'remote_branch_missing') ||
    (value === 'branches_confused') ||
    (value === 'remote_unknown') ||
    (value === 'remote_unreachable') ||
    (value === 'remote_not_found') ||
    (value === 'access_denied') ||
    (value === 'server_not_trusted') ||
    (value === 'remote_branches_elsewhere') ||
    (value === 'remotes_overlap') ||
    (value === 'service_unreachable') ||
    (value === 'service_answer_invalid') ||
    (value === 'service_refused') ||
    (value === 'sign_in_not_available') ||
    (value === 'account_not_connected') ||
    (value === 'account_not_accepted') ||
    (value === 'account_not_allowed') ||
    (value === 'keychain_unavailable') ||
    (value === 'organization_not_approved') ||
    (value === 'project_not_found') ||
    (value === 'change_request_changed') ||
    (value === 'change_request_not_mergeable') ||
    (value === 'too_many_requests') ||
    (value === 'browser_not_opened') ||
    (value === 'settings_not_saved') ||
    (value === 'operation_unknown') ||
    (value === 'operation_input_invalid') ||
    (value === 'session_required') ||
    (value === 'login_code_invalid') ||
    (value === 'request_rejected') ||
    (value === 'internal'));
}

export function isFetchOutcome(value: unknown): value is FetchOutcome {
  return ((((value === 'done'))) ||
    (value === 'skipped'));
}

export function isFetchedRequest(value: unknown): value is FetchedRequest {
  return isRecord(value) &&
    isCommitId(value.commit) &&
    isCommitId(value.since);
}

export function isFileChange(value: unknown): value is FileChange {
  return isRecord(value) &&
    isChangeKind(value.change) &&
    typeof value.path === 'string';
}

export function isFileDifference(value: unknown): value is FileDifference {
  return ((isRecord(value) &&
    value.kind === 'text' &&
    typeof value.newEndsWithNewline === 'boolean' &&
    typeof value.oldEndsWithNewline === 'boolean' &&
    Array.isArray(value.parts) && value.parts.every((item: unknown) => isDifferencePart(item)) &&
    ((isDifferenceVersion(value.version)) ||
    (value.version === null))) ||
    (isRecord(value) &&
    value.kind === 'binary') ||
    (isRecord(value) &&
    value.kind === 'too_large') ||
    (isRecord(value) &&
    value.kind === 'same_content'));
}

export function isFirstFiles(value: unknown): value is FirstFiles {
  return ((isRecord(value) &&
    value.kind === 'written') ||
    (isRecord(value) &&
    value.kind === 'interrupted') ||
    (isRecord(value) &&
    value.kind === 'missing' &&
    typeof value.reason === 'string'));
}

export function isGitDanger(value: unknown): value is GitDanger {
  return ((value === 'opening') ||
    (value === 'cloning'));
}

export function isGitInfo(value: unknown): value is GitInfo {
  return ((isRecord(value) &&
    ((isGitDanger(value.danger)) ||
    (value.danger === null)) &&
    value.kind === 'available' &&
    typeof value.version === 'string') ||
    (isRecord(value) &&
    isErrorCode(value.code) &&
    typeof value.detail === 'string' &&
    value.kind === 'unavailable'));
}

export function isHardReset(value: unknown): value is HardReset {
  return isRecord(value) &&
    Array.isArray(value.keptInTrash) && value.keptInTrash.every((item: unknown) => typeof item === 'string');
}

export function isHead(value: unknown): value is Head {
  return ((isRecord(value) &&
    isCommitId(value.commit) &&
    value.kind === 'branch' &&
    typeof value.name === 'string') ||
    (isRecord(value) &&
    isCommitId(value.commit) &&
    value.kind === 'detached') ||
    (isRecord(value) &&
    value.kind === 'unborn' &&
    typeof value.name === 'string'));
}

export function isHistoryMatches(value: unknown): value is HistoryMatches {
  return isRecord(value) &&
    typeof value.revision === 'number' &&
    Array.isArray(value.rows) && value.rows.every((item: unknown) => typeof item === 'number');
}

export function isHistoryPlace(value: unknown): value is HistoryPlace {
  return isRecord(value) &&
    typeof value.revision === 'number' &&
    ((typeof value.row === 'number') ||
    (value.row === null));
}

export function isHistoryRow(value: unknown): value is HistoryRow {
  return isRecord(value) &&
    typeof value.author === 'string' &&
    typeof value.authorEmail === 'string' &&
    typeof value.color === 'number' &&
    typeof value.committedAt === 'number' &&
    Array.isArray(value.edges) && value.edges.every((item: unknown) => isEdge(item)) &&
    isCommitId(value.id) &&
    isRowKind(value.kind) &&
    typeof value.lane === 'number' &&
    typeof value.subject === 'string';
}

export function isHistoryRows(value: unknown): value is HistoryRows {
  return isRecord(value) &&
    ((typeof value.headRow === 'number') ||
    (value.headRow === null)) &&
    typeof value.isComplete === 'boolean' &&
    typeof value.laneCount === 'number' &&
    typeof value.revision === 'number' &&
    typeof value.rowCount === 'number' &&
    Array.isArray(value.rows) && value.rows.every((item: unknown) => isHistoryRow(item));
}

export function isHostedProject(value: unknown): value is HostedProject {
  return isRecord(value) &&
    isProjectPlace(value.place) &&
    ((typeof value.remote === 'string') ||
    (value.remote === null)) &&
    isHostingService(value.service);
}

export function isHostingService(value: unknown): value is HostingService {
  return ((value === 'github') ||
    (value === 'gitlab'));
}

export function isKnownEditor(value: unknown): value is KnownEditor {
  return ((value === 'visual_studio_code') ||
    (value === 'vs_codium') ||
    (value === 'cursor') ||
    (value === 'zed') ||
    (value === 'sublime_text') ||
    (value === 'notepad_plus_plus') ||
    (value === 'notepad') ||
    (value === 'text_edit') ||
    (value === 'gnome_text_editor') ||
    (value === 'gedit') ||
    (value === 'kate') ||
    (value === 'mousepad'));
}

export function isKnownIdentity(value: unknown): value is KnownIdentity {
  return isRecord(value) &&
    ((typeof value.email === 'string') ||
    (value.email === null)) &&
    ((typeof value.name === 'string') ||
    (value.name === null));
}

export function isKnownRemotes(value: unknown): value is KnownRemotes {
  return isRecord(value) &&
    ((typeof value.current === 'string') ||
    (value.current === null)) &&
    Array.isArray(value.leftOut) && value.leftOut.every((item: unknown) => isLeftOutName(item)) &&
    Array.isArray(value.remotes) && value.remotes.every((item: unknown) => isRemote(item)) &&
    ((typeof value.sending === 'string') ||
    (value.sending === null));
}

export function isLeftOutName(value: unknown): value is LeftOutName {
  return isRecord(value) &&
    typeof value.isTag === 'boolean' &&
    typeof value.name === 'string' &&
    typeof value.remote === 'string' &&
    isWhyLeftOut(value.why);
}

export function isLineCount(value: unknown): value is LineCount {
  return isRecord(value) &&
    ((isChangedLines(value.lines)) ||
    (value.lines === null)) &&
    typeof value.path === 'string';
}

export function isLineEnding(value: unknown): value is LineEnding {
  return ((value === 'lf') ||
    (value === 'crlf'));
}

export function isLinkedWorkTree(value: unknown): value is LinkedWorkTree {
  return isRecord(value) &&
    ((typeof value.branch === 'string') ||
    (value.branch === null)) &&
    ((isCommitId(value.commit)) ||
    (value.commit === null)) &&
    typeof value.isCurrent === 'boolean' &&
    typeof value.path === 'string';
}

export function isListedRequest(value: unknown): value is ListedRequest {
  return isRecord(value) &&
    isReferenceName(value.localBranch) &&
    isChangeRequestSummary(value.request);
}

export function isLocalBranch(value: unknown): value is LocalBranch {
  return isRecord(value) &&
    isCommitId(value.commit) &&
    typeof value.name === 'string' &&
    ((typeof value.upstream === 'string') ||
    (value.upstream === null));
}

export function isLoggedCommand(value: unknown): value is LoggedCommand {
  return isRecord(value) &&
    Array.isArray(value.arguments) && value.arguments.every((item: unknown) => typeof item === 'string') &&
    ((isCommandEnding(value.ending)) ||
    (value.ending === null)) &&
    typeof value.fileCount === 'number' &&
    Array.isArray(value.files) && value.files.every((item: unknown) => typeof item === 'string') &&
    typeof value.hasInput === 'boolean' &&
    typeof value.id === 'number' &&
    typeof value.isChange === 'boolean' &&
    ((typeof value.operation === 'string') ||
    (value.operation === null)) &&
    ((isRequestId(value.request)) ||
    (value.request === null)) &&
    typeof value.startedAt === 'number';
}

export function isMergeObstacle(value: unknown): value is MergeObstacle {
  return ((((value === 'draft') ||
    (value === 'conflicts') ||
    (value === 'checks_failed') ||
    (value === 'checks_running') ||
    (value === 'review_missing') ||
    (value === 'changes_requested'))) ||
    (value === 'discussions_open') ||
    (value === 'outdated') ||
    (value === 'undecided') ||
    (value === 'other_rule'));
}

export function isMergeWay(value: unknown): value is MergeWay {
  return ((value === 'usual') ||
    (value === 'merge') ||
    (value === 'squash') ||
    (value === 'rebase'));
}

export function isMissingCommits(value: unknown): value is MissingCommits {
  return isRecord(value) &&
    Array.isArray(value.commits) && value.commits.every((item: unknown) => isCommitSummary(item)) &&
    typeof value.total === 'number';
}

export function isNetworkActivity(value: unknown): value is NetworkActivity {
  return isRecord(value) &&
    typeof value.isAutomatic === 'boolean' &&
    typeof value.operation === 'string' &&
    ((isNetworkQuestion(value.question)) ||
    (value.question === null)) &&
    typeof value.remote === 'string' &&
    ((isTransfer(value.transfer)) ||
    (value.transfer === null));
}

export function isNetworkQuestion(value: unknown): value is NetworkQuestion {
  return isRecord(value) &&
    isQuestionAbout(value.about) &&
    typeof value.id === 'number';
}

export function isNextUndo(value: unknown): value is NextUndo {
  return isRecord(value) &&
    isUndoLabel(value.change) &&
    typeof value.step === 'number';
}

export function isOpenRequests(value: unknown): value is OpenRequests {
  return ((isRecord(value) &&
    value.kind === 'no_service') ||
    (isRecord(value) &&
    value.kind === 'no_account' &&
    isServerAddress(value.server) &&
    isHostingService(value.service)) ||
    (isRecord(value) &&
    isHostedProject(value.current) &&
    value.kind === 'found' &&
    Array.isArray(value.projects) && value.projects.every((item: unknown) => isHostedProject(item)) &&
    Array.isArray(value.requests) && value.requests.every((item: unknown) => isListedRequest(item)) &&
    typeof value.total === 'number' &&
    ((isReferenceName(value.usual)) ||
    (value.usual === null))));
}

export function isOpinion(value: unknown): value is Opinion {
  return ((((value === 'approved') ||
    (value === 'changes_requested'))) ||
    (value === 'awaited') ||
    (value === 'commented'));
}

export function isOverwriteForecast(value: unknown): value is OverwriteForecast {
  return ((isRecord(value) &&
    isRemoteDifference(value.difference) &&
    value.kind === 'ready') ||
    (isRecord(value) &&
    value.kind === 'nothing_there') ||
    (isRecord(value) &&
    isUndecidedPlace(value.choice) &&
    value.kind === 'undecided'));
}

export function isPartKind(value: unknown): value is PartKind {
  return ((value === 'same') ||
    (value === 'removed') ||
    (value === 'added'));
}

export function isPausedOperation(value: unknown): value is PausedOperation {
  return ((isRecord(value) &&
    isCommitId(value.commit) &&
    ((typeof value.from === 'string') ||
    (value.from === null)) &&
    value.kind === 'merge') ||
    (isRecord(value) &&
    ((typeof value.branch === 'string') ||
    (value.branch === null)) &&
    ((isCommitId(value.commit)) ||
    (value.commit === null)) &&
    value.kind === 'rebase' &&
    isCommitId(value.onto) &&
    typeof value.step === 'number' &&
    typeof value.total === 'number') ||
    (isRecord(value) &&
    ((isCommitId(value.commit)) ||
    (value.commit === null)) &&
    value.kind === 'cherry_pick' &&
    typeof value.remaining === 'number') ||
    (isRecord(value) &&
    ((isCommitId(value.commit)) ||
    (value.commit === null)) &&
    value.kind === 'revert' &&
    typeof value.remaining === 'number') ||
    (isRecord(value) &&
    value.kind === 'apply_patches' &&
    typeof value.step === 'number' &&
    typeof value.total === 'number') ||
    (isRecord(value) &&
    value.kind === 'work_return' &&
    isCommitId(value.stash)));
}

export function isPerson(value: unknown): value is Person {
  return isRecord(value) &&
    typeof value.login === 'string' &&
    ((typeof value.name === 'string') ||
    (value.name === null)) &&
    ((isPictureId(value.picture)) ||
    (value.picture === null));
}

export function isPictureId(value: unknown): value is PictureId {
  return typeof value === 'string';
}

export function isPictureKind(value: unknown): value is PictureKind {
  return ((value === 'png') ||
    (value === 'jpeg') ||
    (value === 'gif') ||
    (value === 'webp'));
}

export function isProgram(value: unknown): value is Program {
  return isRecord(value) &&
    typeof value.command === 'string' &&
    typeof value.isFromRepository === 'boolean' &&
    isProgramKind(value.kind) &&
    typeof value.origin === 'string' &&
    ((typeof value.version === 'string') ||
    (value.version === null));
}

export function isProgramKind(value: unknown): value is ProgramKind {
  return ((((value === 'program'))) ||
    (value === 'setting'));
}

export function isProgramUse(value: unknown): value is ProgramUse {
  return isRecord(value) &&
    typeof value.isTrusted === 'boolean' &&
    Array.isArray(value.programs) && value.programs.every((item: unknown) => isProgram(item)) &&
    typeof value.usesFilters === 'boolean';
}

export function isProject(value: unknown): value is Project {
  return isRecord(value) &&
    typeof value.address === 'string' &&
    ((typeof value.changedAt === 'number') ||
    (value.changedAt === null)) &&
    typeof value.description === 'string' &&
    typeof value.isPrivate === 'boolean' &&
    isProjectPath(value.path);
}

export function isProjectPage(value: unknown): value is ProjectPage {
  return isRecord(value) &&
    ((typeof value.next === 'string') ||
    (value.next === null)) &&
    Array.isArray(value.projects) && value.projects.every((item: unknown) => isProject(item));
}

export function isProjectPath(value: unknown): value is ProjectPath {
  return typeof value === 'string';
}

export function isProjectPlace(value: unknown): value is ProjectPlace {
  return isRecord(value) &&
    isProjectPath(value.project) &&
    isServerAddress(value.server);
}

export function isProposal(value: unknown): value is Proposal {
  return isRecord(value) &&
    typeof value.body === 'string' &&
    ((typeof value.commits === 'number') ||
    (value.commits === null)) &&
    typeof value.title === 'string';
}

export function isPullOutcome(value: unknown): value is PullOutcome {
  return ((isRecord(value) &&
    value.kind === 'up_to_date') ||
    (isRecord(value) &&
    typeof value.from === 'string' &&
    typeof value.isWorkStashed === 'boolean' &&
    Array.isArray(value.keptInTrash) && value.keptInTrash.every((item: unknown) => typeof item === 'string') &&
    value.kind === 'done' &&
    typeof value.received === 'number' &&
    typeof value.withdrawn === 'number') ||
    (isRecord(value) &&
    value.kind === 'conflicts') ||
    (isRecord(value) &&
    value.kind === 'paused') ||
    (isRecord(value) &&
    value.kind === 'refused' &&
    typeof value.output === 'string') ||
    (isRecord(value) &&
    isAnyBranch(value.from) &&
    value.kind === 'rewritten' &&
    isCommitId(value.last) &&
    typeof value.own === 'number' &&
    Array.isArray(value.withdrawn) && value.withdrawn.every((item: unknown) => isCommitSummary(item))) ||
    (isRecord(value) &&
    value.kind === 'branch_changed'));
}

export function isPushOutcome(value: unknown): value is PushOutcome {
  return ((isRecord(value) &&
    ((typeof value.commits === 'number') ||
    (value.commits === null)) &&
    value.kind === 'done' &&
    typeof value.tags === 'number' &&
    isRemotePlace(value.to)) ||
    (isRecord(value) &&
    value.kind === 'up_to_date' &&
    isRemotePlace(value.to)) ||
    (isRecord(value) &&
    isRemoteDifference(value.difference) &&
    value.kind === 'behind') ||
    (isRecord(value) &&
    isUndecidedPlace(value.choice) &&
    value.kind === 'undecided') ||
    (isRecord(value) &&
    value.kind === 'unconfirmed' &&
    isRemote(value.remote)) ||
    (isRecord(value) &&
    value.kind === 'rejected' &&
    typeof value.output === 'string') ||
    (isRecord(value) &&
    value.kind === 'refused' &&
    typeof value.output === 'string'));
}

export function isPutAside(value: unknown): value is PutAside {
  return isRecord(value) &&
    Array.isArray(value.keptInTrash) && value.keptInTrash.every((item: unknown) => typeof item === 'string');
}

export function isQuestionAbout(value: unknown): value is QuestionAbout {
  return ((isRecord(value) &&
    typeof value.canBeKept === 'boolean' &&
    typeof value.isExposed === 'boolean' &&
    value.kind === 'account' &&
    typeof value.server === 'string' &&
    ((typeof value.user === 'string') ||
    (value.user === null))) ||
    (isRecord(value) &&
    typeof value.key === 'string' &&
    value.kind === 'passphrase') ||
    (isRecord(value) &&
    typeof value.fingerprint === 'string' &&
    value.kind === 'unknown_server' &&
    typeof value.server === 'string') ||
    (isRecord(value) &&
    value.kind === 'other' &&
    typeof value.text === 'string'));
}

export function isReadPicture(value: unknown): value is ReadPicture {
  return isRecord(value) &&
    typeof value.content === 'string' &&
    isPictureKind(value.kind);
}

export function isReadRequest(value: unknown): value is ReadRequest {
  return isRecord(value) &&
    isReferenceName(value.localBranch) &&
    isChangeRequest(value.request);
}

export function isRecentRepository(value: unknown): value is RecentRepository {
  return isRecord(value) &&
    typeof value.name === 'string' &&
    typeof value.openedAt === 'number' &&
    typeof value.path === 'string';
}

export function isReferenceName(value: unknown): value is ReferenceName {
  return typeof value === 'string';
}

export function isReferences(value: unknown): value is References {
  return isRecord(value) &&
    Array.isArray(value.branches) && value.branches.every((item: unknown) => isLocalBranch(item)) &&
    isHead(value.head) &&
    Array.isArray(value.remoteBranches) && value.remoteBranches.every((item: unknown) => isRemoteBranch(item)) &&
    Array.isArray(value.stashes) && value.stashes.every((item: unknown) => isStash(item)) &&
    Array.isArray(value.tags) && value.tags.every((item: unknown) => isTag(item)) &&
    Array.isArray(value.workTrees) && value.workTrees.every((item: unknown) => isLinkedWorkTree(item));
}

export function isRemote(value: unknown): value is Remote {
  return isRecord(value) &&
    typeof value.name === 'string' &&
    Array.isArray(value.sendsTo) && value.sendsTo.every((item: unknown) => typeof item === 'string') &&
    typeof value.updatesBranches === 'boolean' &&
    typeof value.url === 'string';
}

export function isRemoteBranch(value: unknown): value is RemoteBranch {
  return isRecord(value) &&
    isCommitId(value.commit) &&
    typeof value.name === 'string' &&
    typeof value.remote === 'string';
}

export function isRemoteDeletion(value: unknown): value is RemoteDeletion {
  return ((isRecord(value) &&
    value.kind === 'done') ||
    (isRecord(value) &&
    value.kind === 'already_gone') ||
    (isRecord(value) &&
    value.kind === 'changed') ||
    (isRecord(value) &&
    value.kind === 'unconfirmed' &&
    isRemote(value.remote)) ||
    (isRecord(value) &&
    value.kind === 'rejected' &&
    typeof value.output === 'string') ||
    (isRecord(value) &&
    value.kind === 'refused' &&
    typeof value.output === 'string'));
}

export function isRemoteDifference(value: unknown): value is RemoteDifference {
  return isRecord(value) &&
    typeof value.branch === 'string' &&
    isCommitId(value.commit) &&
    typeof value.isOwnRewrite === 'boolean' &&
    isMissingCommits(value.missing) &&
    isRemotePlace(value.to);
}

export function isRemotePlace(value: unknown): value is RemotePlace {
  return isRecord(value) &&
    isReferenceName(value.name) &&
    typeof value.remote === 'string';
}

export function isRepository(value: unknown): value is Repository {
  return isRecord(value) &&
    isRepositoryId(value.id) &&
    isRepositoryLayout(value.layout) &&
    typeof value.name === 'string';
}

export function isRepositoryChange(value: unknown): value is RepositoryChange {
  return isRecord(value) &&
    typeof value.files === 'boolean' &&
    typeof value.references === 'boolean';
}

export function isRepositoryId(value: unknown): value is RepositoryId {
  return typeof value === 'string';
}

export function isRepositoryLayout(value: unknown): value is RepositoryLayout {
  return ((isRecord(value) &&
    typeof value.gitDir === 'string' &&
    value.kind === 'bare') ||
    (isRecord(value) &&
    typeof value.commonDir === 'string' &&
    typeof value.gitDir === 'string' &&
    value.kind === 'work_tree' &&
    typeof value.workTree === 'string'));
}

export function isRequestId(value: unknown): value is RequestId {
  return typeof value === 'string';
}

export function isRequestSource(value: unknown): value is RequestSource {
  return ((isRecord(value) &&
    value.kind === 'same_project') ||
    (isRecord(value) &&
    value.kind === 'fork' &&
    isProjectPath(value.project)) ||
    (isRecord(value) &&
    value.kind === 'unknown'));
}

export function isRequestState(value: unknown): value is RequestState {
  return ((((value === 'open') ||
    (value === 'merged'))) ||
    (value === 'closed'));
}

export function isRequestTarget(value: unknown): value is RequestTarget {
  return isRecord(value) &&
    Array.isArray(value.branches) && value.branches.every((item: unknown) => isReferenceName(item)) &&
    Array.isArray(value.reviewers) && value.reviewers.every((item: unknown) => isPerson(item)) &&
    ((isReferenceName(value.usual)) ||
    (value.usual === null));
}

export function isResolution(value: unknown): value is Resolution {
  return ((((value === 'theirs'))) ||
    (value === 'ours') ||
    (value === 'edited'));
}

export function isResolvedConflict(value: unknown): value is ResolvedConflict {
  return isRecord(value) &&
    typeof value.path === 'string' &&
    isResolution(value.resolution);
}

export function isReview(value: unknown): value is Review {
  return isRecord(value) &&
    typeof value.isOwn === 'boolean' &&
    isOpinion(value.opinion) &&
    isReviewer(value.reviewer) &&
    typeof value.text === 'string';
}

export function isReviewer(value: unknown): value is Reviewer {
  return ((isRecord(value) &&
    value.kind === 'person' &&
    isPerson(value.person)) ||
    (isRecord(value) &&
    value.kind === 'team' &&
    typeof value.name === 'string'));
}

export function isRowKind(value: unknown): value is RowKind {
  return ((value === 'commit') ||
    (value === 'merge') ||
    (value === 'stash'));
}

export function isServerAddress(value: unknown): value is ServerAddress {
  return typeof value === 'string';
}

export function isSignInOffer(value: unknown): value is SignInOffer {
  return isRecord(value) &&
    typeof value.code === 'string' &&
    isHostingService(value.service);
}

export function isSignInOutcome(value: unknown): value is SignInOutcome {
  return ((isRecord(value) &&
    isConnectedAccount(value.account) &&
    value.kind === 'connected') ||
    (isRecord(value) &&
    value.kind === 'refused') ||
    (isRecord(value) &&
    value.kind === 'expired') ||
    (isRecord(value) &&
    value.kind === 'interrupted'));
}

export function isSignature(value: unknown): value is Signature {
  return isRecord(value) &&
    typeof value.at === 'number' &&
    typeof value.email === 'string' &&
    typeof value.name === 'string';
}

export function isStash(value: unknown): value is Stash {
  return isRecord(value) &&
    isCommitId(value.base) &&
    isCommitId(value.commit) &&
    typeof value.createdAt === 'number' &&
    typeof value.message === 'string';
}

export function isTag(value: unknown): value is Tag {
  return isRecord(value) &&
    isCommitId(value.commit) &&
    typeof value.name === 'string';
}

export function isTagPushOutcome(value: unknown): value is TagPushOutcome {
  return ((isRecord(value) &&
    value.kind === 'done' &&
    typeof value.remote === 'string') ||
    (isRecord(value) &&
    value.kind === 'up_to_date' &&
    typeof value.remote === 'string') ||
    (isRecord(value) &&
    value.kind === 'taken' &&
    typeof value.remote === 'string') ||
    (isRecord(value) &&
    value.kind === 'unconfirmed' &&
    isRemote(value.remote)) ||
    (isRecord(value) &&
    value.kind === 'rejected' &&
    typeof value.output === 'string') ||
    (isRecord(value) &&
    value.kind === 'refused' &&
    typeof value.output === 'string'));
}

export function isTextEncoding(value: unknown): value is TextEncoding {
  return ((((value === 'utf-8'))) ||
    (value === 'windows-1252'));
}

export function isTransfer(value: unknown): value is Transfer {
  return isRecord(value) &&
    ((typeof value.bytes === 'number') ||
    (value.bytes === null)) &&
    ((typeof value.percent === 'number') ||
    (value.percent === null)) &&
    isTransferPhase(value.phase);
}

export function isTransferPhase(value: unknown): value is TransferPhase {
  return ((value === 'preparing') ||
    (value === 'moving') ||
    (value === 'assembling') ||
    (value === 'writing_files') ||
    (value === 'joining'));
}

export function isTried(value: unknown): value is Tried {
  return isRecord(value) &&
    isReferenceName(value.branch) &&
    typeof value.otherCommits === 'number' &&
    isChangeOutcome(value.outcome);
}

export function isUndecidedPlace(value: unknown): value is UndecidedPlace {
  return isRecord(value) &&
    typeof value.branch === 'string' &&
    ((isRemotePlace(value.followed)) ||
    (value.followed === null)) &&
    ((typeof value.remote === 'string') ||
    (value.remote === null)) &&
    Array.isArray(value.remotes) && value.remotes.every((item: unknown) => typeof item === 'string');
}

export function isUndoLabel(value: unknown): value is UndoLabel {
  return ((isRecord(value) &&
    value.kind === 'commit' &&
    typeof value.subject === 'string') ||
    (isRecord(value) &&
    value.kind === 'amend' &&
    typeof value.subject === 'string') ||
    (isRecord(value) &&
    typeof value.files === 'number' &&
    value.kind === 'discard') ||
    (isRecord(value) &&
    value.kind === 'discard_lines' &&
    typeof value.lines === 'number') ||
    (isRecord(value) &&
    value.kind === 'branch_created' &&
    typeof value.name === 'string') ||
    (isRecord(value) &&
    value.kind === 'switched' &&
    typeof value.to === 'string') ||
    (isRecord(value) &&
    typeof value.from === 'string' &&
    value.kind === 'branch_renamed' &&
    typeof value.to === 'string') ||
    (isRecord(value) &&
    value.kind === 'branch_deleted' &&
    typeof value.name === 'string') ||
    (isRecord(value) &&
    value.kind === 'tag_created' &&
    typeof value.name === 'string') ||
    (isRecord(value) &&
    value.kind === 'tag_deleted' &&
    typeof value.name === 'string') ||
    (isRecord(value) &&
    value.kind === 'stashed') ||
    (isRecord(value) &&
    value.kind === 'stash_applied') ||
    (isRecord(value) &&
    value.kind === 'stash_popped') ||
    (isRecord(value) &&
    value.kind === 'stash_dropped') ||
    (isRecord(value) &&
    typeof value.folder === 'string' &&
    value.kind === 'work_tree_added') ||
    (isRecord(value) &&
    typeof value.folder === 'string' &&
    value.kind === 'work_tree_removed') ||
    (isRecord(value) &&
    typeof value.from === 'string' &&
    value.kind === 'merged') ||
    (isRecord(value) &&
    value.kind === 'fast_forwarded' &&
    typeof value.to === 'string') ||
    (isRecord(value) &&
    typeof value.from === 'string' &&
    value.kind === 'pulled') ||
    (isRecord(value) &&
    value.kind === 'rebased' &&
    typeof value.onto === 'string') ||
    (isRecord(value) &&
    value.kind === 'cherry_picked' &&
    typeof value.subject === 'string') ||
    (isRecord(value) &&
    value.kind === 'reverted' &&
    typeof value.subject === 'string') ||
    (isRecord(value) &&
    value.kind === 'reset' &&
    typeof value.to === 'string') ||
    (isRecord(value) &&
    value.kind === 'remote_added' &&
    typeof value.name === 'string') ||
    (isRecord(value) &&
    typeof value.from === 'string' &&
    value.kind === 'remote_renamed' &&
    typeof value.to === 'string') ||
    (isRecord(value) &&
    value.kind === 'remote_moved' &&
    typeof value.name === 'string') ||
    (isRecord(value) &&
    value.kind === 'remote_removed' &&
    typeof value.name === 'string') ||
    (isRecord(value) &&
    value.kind === 'followed' &&
    typeof value.name === 'string') ||
    (isRecord(value) &&
    value.kind === 'conflict_resolved' &&
    typeof value.path === 'string') ||
    (isRecord(value) &&
    value.kind === 'conflict_reopened' &&
    typeof value.path === 'string'));
}

export function isUndone(value: unknown): value is Undone {
  return isRecord(value) &&
    typeof value.areChoicesStashed === 'boolean' &&
    isUndoLabel(value.change) &&
    Array.isArray(value.keptInTrash) && value.keptInTrash.every((item: unknown) => typeof item === 'string') &&
    ((isCommitMessage(value.message)) ||
    (value.message === null));
}

export function isUpstream(value: unknown): value is Upstream {
  return ((isRecord(value) &&
    typeof value.ahead === 'number' &&
    typeof value.behind === 'number' &&
    value.kind === 'tracked' &&
    typeof value.name === 'string') ||
    (isRecord(value) &&
    value.kind === 'gone' &&
    typeof value.name === 'string'));
}

export function isWaitingStashes(value: unknown): value is WaitingStashes {
  return isRecord(value) &&
    ((isCommitId(value.leftBehind)) ||
    (value.leftBehind === null)) &&
    ((isCommitId(value.returning)) ||
    (value.returning === null));
}

export function isWholeReason(value: unknown): value is WholeReason {
  return ((((value === 'binary') ||
    (value === 'too_large'))) ||
    (value === 'removed') ||
    (value === 'not_a_file') ||
    (value === 'pointer') ||
    (value === 'kept_whole'));
}

export function isWhyLeftOut(value: unknown): value is WhyLeftOut {
  return ((isRecord(value) &&
    value.kind === 'not_allowed') ||
    (isRecord(value) &&
    value.kind === 'too_long') ||
    (isRecord(value) &&
    value.kind === 'not_written') ||
    (isRecord(value) &&
    value.kind === 'same_file' &&
    typeof value.other === 'string') ||
    (isRecord(value) &&
    typeof value.followed === 'string' &&
    value.kind === 'in_place_of'));
}

export function isWorkTreeStatus(value: unknown): value is WorkTreeStatus {
  return isRecord(value) &&
    Array.isArray(value.conflicted) && value.conflicted.every((item: unknown) => isConflictedFile(item)) &&
    isHead(value.head) &&
    ((isPausedOperation(value.paused)) ||
    (value.paused === null)) &&
    Array.isArray(value.resolved) && value.resolved.every((item: unknown) => isResolvedConflict(item)) &&
    Array.isArray(value.staged) && value.staged.every((item: unknown) => isFileChange(item)) &&
    typeof value.stashCount === 'number' &&
    Array.isArray(value.unstaged) && value.unstaged.every((item: unknown) => isFileChange(item)) &&
    Array.isArray(value.untracked) && value.untracked.every((item: unknown) => typeof item === 'string') &&
    ((isUpstream(value.upstream)) ||
    (value.upstream === null));
}

/** Controllo della risposta di ogni operazione. */
export const outputGuards: {
  readonly [N in keyof Operations]: (value: unknown) => value is Operations[N]['output'];
} = {
  'account.await': isSignInOutcome,
  'account.connect': isSignInOffer,
  'account.connect_with_token': isConnectedAccount,
  'account.disconnect': (value): value is null => value === null,
  'account.interrupt': (value): value is null => value === null,
  'account.list': (value): value is ReadonlyArray<ConnectedAccount> => Array.isArray(value) && value.every((item: unknown) => isConnectedAccount(item)),
  'change_request.check_out': isTried,
  'change_request.create': isCreatedRequest,
  'change_request.fetch': isFetchedRequest,
  'change_request.list': isOpenRequests,
  'change_request.mark_ready': (value): value is null => value === null,
  'change_request.merge': (value): value is null => value === null,
  'change_request.propose': isProposal,
  'change_request.read': isReadRequest,
  'change_request.read_target': isRequestTarget,
  'change_request.review': (value): value is null => value === null,
  'page.open': (value): value is null => value === null,
  'picture.of_authors': (value): value is ReadonlyArray<CommitPicture> | null => ((Array.isArray(value) && value.every((item: unknown) => isCommitPicture(item))) ||
    (value === null)),
  'picture.read': isReadPicture,
  'project.list': isProjectPage,
  'app.info': isAppInfo,
  'branch.create': isChangeOutcome,
  'branch.delete': isBranchDeletion,
  'branch.delete_unmerged': (value): value is null => value === null,
  'branch.follow': (value): value is null => value === null,
  'branch.rename': (value): value is null => value === null,
  'branch.reset': (value): value is null => value === null,
  'branch.reset_hard': isHardReset,
  'branch.switch': isChangeOutcome,
  'branch.track': isChangeOutcome,
  'commands.read': isCommandNews,
  'commit.amend': isCommitOutcome,
  'commit.cherry_pick': isChangeOutcome,
  'commit.create': isCommitOutcome,
  'commit.files': (value): value is ReadonlyArray<FileChange> => Array.isArray(value) && value.every((item: unknown) => isFileChange(item)),
  'commit.interrupt': (value): value is null => value === null,
  'commit.line_counts': (value): value is ReadonlyArray<LineCount> => Array.isArray(value) && value.every((item: unknown) => isLineCount(item)),
  'commit.revert': isChangeOutcome,
  'commit.show': isCommitDetails,
  'conflict.choose': (value): value is null => value === null,
  'conflict.open_editor': (value): value is null => value === null,
  'conflict.read': isConflictContent,
  'conflict.reopen': (value): value is null => value === null,
  'conflict.resolve': (value): value is null => value === null,
  'conflict.write': (value): value is null => value === null,
  'diff.commit': isFileDifference,
  'diff.conflicted': isFileDifference,
  'diff.staged': isFileDifference,
  'diff.unstaged': isFileDifference,
  'diff.untracked': isFileDifference,
  'discard.all': (value): value is null => value === null,
  'discard.files': (value): value is null => value === null,
  'discard.lines': (value): value is null => value === null,
  'editor.choose': (value): value is null => value === null,
  'editor.list': (value): value is ReadonlyArray<Editor> => Array.isArray(value) && value.every((item: unknown) => isEditor(item)),
  'head.detach': isChangeOutcome,
  'history.authors': (value): value is ReadonlyArray<string> => Array.isArray(value) && value.every((item: unknown) => typeof item === 'string'),
  'history.colors': (value): value is ReadonlyArray<BranchColor> => Array.isArray(value) && value.every((item: unknown) => isBranchColor(item)),
  'history.find': isHistoryMatches,
  'history.locate': isHistoryPlace,
  'history.published': (value): value is number => typeof value === 'number',
  'history.rows': isHistoryRows,
  'identity.read': isKnownIdentity,
  'identity.save': (value): value is null => value === null,
  'merge.fast_forward': isChangeOutcome,
  'merge.start': isChangeOutcome,
  'network.answer': (value): value is boolean => typeof value === 'boolean',
  'network.interrupt': (value): value is null => value === null,
  'network.read': (value): value is NetworkActivity | null => ((isNetworkActivity(value)) ||
    (value === null)),
  'paused.abort': isAbandonment,
  'paused.continue': isChangeOutcome,
  'paused.skip': isChangeOutcome,
  'pull.merge': isPullOutcome,
  'pull.rebase': isPullOutcome,
  'pull.start': isPullOutcome,
  'push.branch': isPushOutcome,
  'push.publish': isPushOutcome,
  'push.tag': isTagPushOutcome,
  'push.read_overwritten': isOverwriteForecast,
  'push.overwrite': isPushOutcome,
  'push.read_deleted': isDeletedBranch,
  'push.delete_branch': isRemoteDeletion,
  'push.delete_tag': isRemoteDeletion,
  'rebase.start': isChangeOutcome,
  'refs.distances': (value): value is ReadonlyArray<BranchDistance> => Array.isArray(value) && value.every((item: unknown) => isBranchDistance(item)),
  'refs.known': isReferences,
  'refs.list': isReferences,
  'refs.relation': (value): value is BranchRelation | null => ((isBranchRelation(value)) ||
    (value === null)),
  'remote.add': (value): value is null => value === null,
  'remote.change_url': (value): value is null => value === null,
  'remote.confirm': (value): value is null => value === null,
  'remote.fetch': isFetchOutcome,
  'remote.list': isKnownRemotes,
  'remote.remove': (value): value is null => value === null,
  'remote.rename': (value): value is null => value === null,
  'repo.distrust': (value): value is null => value === null,
  'repo.forget': (value): value is null => value === null,
  'repo.open': isRepository,
  'repo.clone': isCloned,
  'repo.programs': isProgramUse,
  'repo.recent': (value): value is ReadonlyArray<RecentRepository> => Array.isArray(value) && value.every((item: unknown) => isRecentRepository(item)),
  'repo.status': isWorkTreeStatus,
  'repo.trust': (value): value is null => value === null,
  'stage.files': (value): value is null => value === null,
  'stage.lines': (value): value is null => value === null,
  'stash.apply': isChangeOutcome,
  'stash.drop': (value): value is null => value === null,
  'stash.pop': isChangeOutcome,
  'stash.push': isPutAside,
  'tag.create': (value): value is null => value === null,
  'tag.delete': (value): value is null => value === null,
  'undo.last': isUndone,
  'undo.next': (value): value is NextUndo | null => ((isNextUndo(value)) ||
    (value === null)),
  'unstage.files': (value): value is null => value === null,
  'unstage.lines': (value): value is null => value === null,
  'waiting.forget': (value): value is null => value === null,
  'waiting.read': isWaitingStashes,
  'worktree.add': (value): value is null => value === null,
  'worktree.remove': (value): value is null => value === null,
};
