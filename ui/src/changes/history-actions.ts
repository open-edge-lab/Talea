import type { AnyBranch, CommitId, Since } from '../generated/api';
import type { WorkspaceParts } from '../workspace/workspace-state';
import type { Changing } from './changing';
import { move } from './moving';

const EVERYTHING = { references: true, files: true };

/** Azioni che cambiano la storia del branch corrente. */
export interface HistoryActions {
  readonly merge: (branch: AnyBranch) => Promise<void>;
  /** Porta il branch corrente dove si trova un altro. */
  readonly fastForward: (branch: AnyBranch) => Promise<void>;
  /** Fa partire il branch corrente da un altro. */
  readonly rebase: (branch: AnyBranch) => Promise<void>;
  readonly cherryPick: (commit: CommitId, subject: string) => Promise<void>;
  readonly revert: (commit: CommitId, subject: string) => Promise<void>;
  /** Riporta il branch a un commit. I file restano come sono. */
  readonly reset: (commit: CommitId) => Promise<void>;
  /** Chiede conferma, poi riporta il branch a un commit e scarta tutto. */
  readonly resetHard: (commit: CommitId) => Promise<void>;
}

export function createHistoryActions(parts: WorkspaceParts, changing: Changing): HistoryActions {
  const { transport, repository: opened } = parts;
  const repository = opened.id;
  const { ask, call, settle } = changing;

  /** Quanti commit, fra quelli che cambierebbero, sono già in un remoto. */
  async function countPublished(since: Since): Promise<number> {
    const published = await transport.call('history.published', { repository, since });
    // Se non si riesce a saperlo, il motivo lo dirà l'operazione stessa.
    return published.ok === true ? published.value : 0;
  }

  /** Riscrivere commit che altri possono avere già scaricato va deciso di proposito. */
  async function rewrite(since: Since, run: () => Promise<unknown>): Promise<void> {
    const commits = await countPublished(since);
    if (commits === 0) {
      await run();
      return;
    }
    const confirm = async () => {
      // La domanda si chiude: può servirne un'altra, se delle modifiche locali sono d'intralcio.
      void run();
      return null;
    };
    await ask({ kind: 'rewrite_published', commits, confirm });
  }

  return {
    merge: async (branch) => {
      await move(
        changing,
        (localChanges) => call('merge.start', { repository, branch, localChanges }),
        { kind: 'merged', from: nameOfBranch(branch) },
      );
    },
    fastForward: async (branch) => {
      await move(
        changing,
        (localChanges) => call('merge.fast_forward', { repository, branch, localChanges }),
        { kind: 'fast_forwarded', to: nameOfBranch(branch) },
      );
    },
    rebase: (branch) =>
      rewrite({ kind: 'branch', branch }, () =>
        move(
          changing,
          (localChanges) => call('rebase.start', { repository, onto: branch, localChanges }),
          { kind: 'rebased', onto: nameOfBranch(branch) },
        ),
      ),
    cherryPick: async (commit, subject) => {
      await move(
        changing,
        (localChanges) => call('commit.cherry_pick', { repository, commit, localChanges }),
        { kind: 'cherry_picked', subject },
      );
    },
    revert: async (commit, subject) => {
      await move(
        changing,
        (localChanges) => call('commit.revert', { repository, commit, localChanges }),
        { kind: 'reverted', subject },
      );
    },
    reset: (commit) =>
      rewrite({ kind: 'commit', commit }, async () => {
        const result = await call('branch.reset', { repository, commit });
        await settle(result, EVERYTHING, { kind: 'reset', to: commit.slice(0, 7) });
      }),
    resetHard: async (commit) => {
      const published = await countPublished({ kind: 'commit', commit });
      const confirm = async () => {
        const result = await call('branch.reset_hard', { repository, commit });
        await settle(result, EVERYTHING, { kind: 'reset', to: commit.slice(0, 7) });
        return null;
      };
      await ask({ kind: 'reset_hard', commit, published, confirm });
    },
  };
}

/** Come lo scrive git: `topic`, `origin/topic`. */
export function nameOfBranch(branch: AnyBranch): string {
  return branch.kind === 'local' ? branch.name : `${branch.remote}/${branch.name}`;
}
