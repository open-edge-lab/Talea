import { useMemo } from 'react';
import type { ChangesActions } from '../changes/changes-store';
import type { CommitId } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { Messages } from '../i18n/messages';
import { nameOfHead } from '../paused/sides';
import { useChanges, useWorkspace, useWorkspaceState } from '../workspace/context';
import { branchEntries, joiningEntries } from './branch-entries';
import { commitEntries, stashEntries, tagEntries, workTreeEntries } from './commit-entries';
import { type MenuEntries, type MenuSubject, type Relation, tidy } from './menu-subject';
import { remoteEntries } from './remote-entries';

/** Ciò che serve alle voci di un menu. */
export interface MenuTools {
  readonly messages: Messages['changing']['menus'];
  readonly remoteMessages: Messages['remotes'];
  readonly sendingMessages: Messages['sending'];
  readonly changes: ChangesActions;
  readonly openRepository: (folder: string) => void;
  /** Con un'operazione in pausa si può fare solo ciò che non la tocca. */
  readonly isPaused: boolean;
  /** Commit su cui si lavora. */
  readonly head: CommitId | null;
  readonly headName: string;
  readonly localBranches: readonly string[];
  /** Vero se si conosce almeno un branch remoto da seguire. */
  readonly hasRemoteBranches: boolean;
  /** Vero se c'è un posto a cui inviare. */
  readonly hasRemotes: boolean;
}

/** Che cosa si può fare con ciò che è stato indicato. */
export function useMenuEntries(subject: MenuSubject, relation: Relation): MenuEntries {
  const tools = useMenuTools();
  switch (subject.kind) {
    case 'local_branch':
    case 'remote_branch':
      return tidy(branchEntries(subject, tools, relation));
    case 'drop':
      return tools.isPaused === true ? [] : joiningEntries(subject.other, tools, relation);
    case 'remote':
      return remoteEntries(subject, tools);
    case 'tag':
      return tagEntries(subject, tools);
    case 'stash':
      return tidy(stashEntries(subject, tools));
    case 'work_tree':
      return workTreeEntries(subject, tools);
    case 'commit':
      return tidy(commitEntries(subject, tools));
  }
}

function useMenuTools(): MenuTools {
  const { changing, remotes: remoteMessages, sending: sendingMessages } = useMessages();
  const { menus: messages } = changing;
  const { openRepository } = useWorkspace();
  const changes = useChanges();
  const status = useWorkspaceState((state) => state.status);
  const references = useWorkspaceState((state) => state.references);
  const hasRemotes = useWorkspaceState((state) => state.remotes.length > 0);
  return useMemo(() => {
    const known = references.kind === 'ready' ? references.value : null;
    const head = known?.head ?? null;
    const isPaused =
      status?.kind === 'ready' &&
      (status.value.paused !== null || status.value.conflicted.length > 0);
    return {
      messages,
      remoteMessages,
      sendingMessages,
      changes,
      openRepository: (folder) => void openRepository(folder),
      isPaused,
      head: head === null || head.kind === 'unborn' ? null : head.commit,
      headName: head === null ? 'HEAD' : nameOfHead(head),
      localBranches: known?.branches.map(({ name }) => name) ?? [],
      hasRemoteBranches: known !== null && known.remoteBranches.length > 0,
      hasRemotes,
    };
  }, [
    messages,
    remoteMessages,
    sendingMessages,
    changes,
    openRepository,
    status,
    references,
    hasRemotes,
  ]);
}
