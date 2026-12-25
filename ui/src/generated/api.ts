// File generato da `npm run generate`: non modificarlo a mano.
// Nasce dalle operazioni in crates/talea-app/src/operations.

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

export type ChangeKind =
  | { readonly kind: 'added' }
  | { readonly kind: 'modified' }
  | { readonly kind: 'deleted' }
  | { readonly kind: 'type_changed' }
  | { readonly from: string; readonly kind: 'renamed' }
  | { readonly from: string; readonly kind: 'copied' };

/**
 * Identificatore completo di un commit: 40 cifre esadecimali con SHA-1, 64 con SHA-256.
 *
 * In memoria è binario, perché di una storia lunga se ne tengono molti; fuori da qui è testo.
 */
export type CommitId = string;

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

/**
 * File con un conflitto ancora da risolvere.
 */
export interface ConflictedFile {
  readonly conflict: ConflictKind;
  readonly path: string;
}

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
  | 'operation_unknown'
  | 'operation_input_invalid'
  | 'session_required'
  | 'login_code_invalid'
  | 'request_rejected'
  | 'internal';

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

/**
 * Un git assente non impedisce a Talea di avviarsi: l'interfaccia spiega come rimediare.
 */
export type GitInfo =
  | { readonly hasUnsafeClone: boolean; readonly kind: 'available'; readonly version: string }
  | { readonly code: ErrorCode; readonly detail: string; readonly kind: 'unavailable' };

/**
 * Punto in cui si trova la cartella di lavoro.
 */
export type Head =
  | { readonly commit: CommitId; readonly kind: 'branch'; readonly name: string }
  | { readonly commit: CommitId; readonly kind: 'detached' }
  | { readonly kind: 'unborn'; readonly name: string };

export interface RepoOpenInput {
  /**
   * Percorso completo della cartella del repository o di una sua sottocartella.
   */
  readonly path: string;
}

export interface RepoStatusInput {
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
 * Identifica una richiesta nei log e nei messaggi mostrati all'utente.
 */
export type RequestId = string;

/**
 * Branch remoto seguito da quello corrente.
 */
export type Upstream =
  | { readonly ahead: number; readonly behind: number; readonly kind: 'tracked'; readonly name: string }
  | { readonly kind: 'gone'; readonly name: string };

/**
 * Differenze fra ultimo commit, stage e cartella di lavoro.
 *
 * Un file con modifiche sia in stage sia fuori compare in entrambi gli elenchi, come nella
 * schermata di commit.
 */
export interface WorkTreeStatus {
  readonly conflicted: ReadonlyArray<ConflictedFile>;
  readonly head: Head;
  readonly staged: ReadonlyArray<FileChange>;
  readonly stashCount: number;
  readonly unstaged: ReadonlyArray<FileChange>;
  readonly untracked: ReadonlyArray<string>;
  /**
   * Branch remoto seguito, se configurato.
   */
  readonly upstream: Upstream | null;
}

/** Input e output di ogni operazione, per nome. */
export interface Operations {
  readonly 'app.info': { readonly input: AppInfoInput; readonly output: AppInfo };
  readonly 'repo.open': { readonly input: RepoOpenInput; readonly output: Repository };
  readonly 'repo.status': { readonly input: RepoStatusInput; readonly output: WorkTreeStatus };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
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

export function isCommitId(value: unknown): value is CommitId {
  return typeof value === 'string';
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

export function isConflictedFile(value: unknown): value is ConflictedFile {
  return isRecord(value) &&
    isConflictKind(value.conflict) &&
    typeof value.path === 'string';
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
    (value === 'operation_unknown') ||
    (value === 'operation_input_invalid') ||
    (value === 'session_required') ||
    (value === 'login_code_invalid') ||
    (value === 'request_rejected') ||
    (value === 'internal'));
}

export function isFileChange(value: unknown): value is FileChange {
  return isRecord(value) &&
    isChangeKind(value.change) &&
    typeof value.path === 'string';
}

export function isGitInfo(value: unknown): value is GitInfo {
  return ((isRecord(value) &&
    typeof value.hasUnsafeClone === 'boolean' &&
    value.kind === 'available' &&
    typeof value.version === 'string') ||
    (isRecord(value) &&
    isErrorCode(value.code) &&
    typeof value.detail === 'string' &&
    value.kind === 'unavailable'));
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

export function isRepository(value: unknown): value is Repository {
  return isRecord(value) &&
    isRepositoryId(value.id) &&
    isRepositoryLayout(value.layout) &&
    typeof value.name === 'string';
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

export function isWorkTreeStatus(value: unknown): value is WorkTreeStatus {
  return isRecord(value) &&
    Array.isArray(value.conflicted) && value.conflicted.every((item: unknown) => isConflictedFile(item)) &&
    isHead(value.head) &&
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
  'app.info': isAppInfo,
  'repo.open': isRepository,
  'repo.status': isWorkTreeStatus,
};
