import { createUnsavedCheck } from '../conflicts/unsaved';
import type { CommitOutcome } from '../generated/api';
import type { Result } from '../transport/transport';
import { filesOfList } from '../workspace/files';
import type { WorkspaceParts } from '../workspace/workspace-state';
import { type CommitProgress, EMPTY_DRAFT } from './changes-state';
import { type Changing, isError } from './changing';
import { joinMessage, type MessageParts, splitMessage } from './commit-message';
import { namesOfAll } from './file-actions';

const EVERYTHING = { references: true, files: true };

/** Azioni sul prossimo commit. */
export interface CommitActions {
  readonly write: (parts: Partial<MessageParts>) => void;
  /** Passa dal prossimo commit all'ultimo, da modificare, e viceversa. */
  readonly setAmending: (isAmending: boolean) => Promise<void>;
  /** Crea il commit, chiedendo prima ciò che manca. */
  readonly commit: () => Promise<void>;
  readonly interrupt: () => Promise<void>;
  /** Riporta indietro l'ultima modifica fatta con Talea, se si può. */
  readonly undo: () => Promise<void>;
}

export function createCommitActions(parts: WorkspaceParts, changing: Changing): CommitActions {
  const { transport, repository, state } = parts;
  const { changes, ask, call, settle } = changing;
  const leavesNothing = createUnsavedCheck(parts, ask);

  const show = (commit: CommitProgress) => changes.setState({ commit });

  /** Commit su cui si lavora e branch remoto che già lo contiene, se si conoscono. */
  function lastCommit() {
    const { references, distances } = state.getState();
    if (references.kind !== 'ready' || references.value.head.kind === 'unborn') {
      return null;
    }
    const { head, branches } = references.value;
    const name = head.kind === 'branch' ? head.name : null;
    const upstream = branches.find((branch) => branch.name === name)?.upstream ?? null;
    const isPushed = name !== null && distances.get(name)?.ahead === 0;
    return { id: head.commit, pushedTo: isPushed === true ? upstream : null };
  }

  async function setAmending(isAmending: boolean): Promise<void> {
    const { draft } = changes.getState();
    if (isAmending === false) {
      changes.setState({ draft: { ...(draft.setAside ?? draft), setAside: null } });
      return;
    }
    const last = lastCommit();
    if (last === null || draft.setAside !== null) {
      return;
    }
    const shown = await transport.call('commit.show', {
      repository: repository.id,
      commit: last.id,
    });
    if (shown.ok === false) {
      changes.setState({ notice: { kind: 'failed', failure: shown.failure } });
      return;
    }
    const { subject, body } = shown.value;
    const { subject: written, body: details } = changes.getState().draft;
    changes.setState({ draft: { subject, body, setAside: { subject: written, body: details } } });
  }

  async function commit(): Promise<void> {
    if (changes.getState().commit.kind === 'running') {
      return;
    }
    const { draft } = changes.getState();
    const pushedTo = draft.setAside === null ? null : (lastCommit()?.pushedTo ?? null);
    if ((await leavesNothing()) === false) {
      return;
    }
    if (pushedTo === null || (await ask({ kind: 'amend_pushed', upstream: pushedTo })) === true) {
      await create();
    }
  }

  async function create(): Promise<void> {
    const { draft } = changes.getState();
    show({ kind: 'running' });
    const result = await send(joinMessage(draft), draft.setAside !== null);
    if (result?.ok === true && result.value.kind === 'created') {
      changes.setState({ draft: EMPTY_DRAFT });
      const kind = draft.setAside === null ? 'commit' : 'amend';
      await settle(result, EVERYTHING, { kind, subject: draft.subject.trim() });
      show({ kind: 'idle' });
      return;
    }
    if (result?.ok === false && isError(result.failure, 'change_interrupted') === true) {
      show({ kind: 'idle' });
      changes.setState({ notice: { kind: 'interrupted' } });
      return;
    }
    show(progressOf(result));
  }

  function send(message: string, isAmending: boolean): Promise<Result<CommitOutcome> | null> {
    if (isAmending === true) {
      return call('commit.amend', { repository: repository.id, message });
    }
    const { status } = state.getState();
    // Con lo stage vuoto un commit prende tutto ciò che si vede.
    const isAll = status?.kind === 'ready' && status.value.staged.length === 0;
    const files = isAll === true ? namesOfAll(filesOfList(status.value, 'unstaged')) : [];
    return call('commit.create', { repository: repository.id, message, files });
  }

  async function undo(): Promise<void> {
    const { undo: next } = changes.getState();
    if (next === null) {
      return;
    }
    // Finché non si sa che cosa viene prima non se ne annullano altre: un doppio clic ne vuole una sola.
    changes.setState({ undo: null });
    const result = await call('undo.last', { repository: repository.id, step: next.step });
    await settle(result, EVERYTHING);
    if (result?.ok !== true) {
      return;
    }
    const { change, message, areChoicesStashed, keptInTrash } = result.value;
    changes.setState({ notice: { kind: 'undone', change, areChoicesStashed, keptInTrash } });
    const { draft } = changes.getState();
    const isEmpty = draft.subject === '' && draft.body === '' && draft.setAside === null;
    if (message !== null && isEmpty === true) {
      // Chi annulla un commit di solito vuole rifarlo un po' diverso.
      const setAside = change.kind === 'amend' ? EMPTY_DRAFT : null;
      changes.setState({ draft: { ...splitMessage(message), setAside } });
    }
  }

  return {
    write: (written) => {
      changes.setState({ draft: { ...changes.getState().draft, ...written } });
    },
    setAmending,
    commit,
    interrupt: async () => {
      const stopped = await transport.call('commit.interrupt', { repository: repository.id });
      if (stopped.ok === false) {
        changes.setState({ notice: { kind: 'failed', failure: stopped.failure } });
      }
    },
    undo,
  };
}

function progressOf(result: Result<CommitOutcome> | null): CommitProgress {
  if (result === null) {
    return { kind: 'idle' };
  }
  if (result.ok === false) {
    return { kind: 'failed', failure: result.failure };
  }
  switch (result.value.kind) {
    case 'created':
      return { kind: 'idle' };
    case 'refused':
      return { kind: 'refused', output: result.value.output };
    case 'nothing_staged':
      return { kind: 'nothing_staged' };
  }
}
