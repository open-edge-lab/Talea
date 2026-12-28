import type { MenuEntries, MenuSubject } from './menu-subject';
import type { MenuTools } from './use-menu-entries';

type Of<K extends MenuSubject['kind']> = Extract<MenuSubject, { kind: K }>;

/** Che cosa si può fare con un commit. */
export function commitEntries({ commit, subject }: Of<'commit'>, tools: MenuTools): MenuEntries {
  const { messages, changes, headName, isPaused } = tools;
  const isHead = commit === tools.head;
  const making: MenuEntries = [
    { label: messages.branchHere, run: () => void changes.createBranch(commit) },
    { label: messages.tagHere, run: () => void changes.createTag(commit) },
    null,
  ];
  if (isPaused === true) {
    return making;
  }
  const opposite = {
    label: messages.revert,
    detail: 'revert',
    run: () => void changes.revert(commit, subject),
  };
  if (isHead === true) {
    return [...making, opposite];
  }
  return [
    ...making,
    {
      label: messages.cherryPick(headName),
      detail: 'cherry-pick',
      run: () => void changes.cherryPick(commit, subject),
    },
    opposite,
    {
      label: messages.detach,
      detail: 'checkout',
      run: () => void changes.switchToCommit(commit),
    },
    null,
    {
      label: messages.reset(headName),
      detail: 'reset',
      run: () => void changes.reset(commit),
    },
    {
      label: messages.resetHard(headName),
      detail: 'reset hard',
      isDangerous: true,
      run: () => void changes.resetHard(commit),
    },
  ];
}

export function tagEntries({ name, commit }: Of<'tag'>, tools: MenuTools): MenuEntries {
  const { messages, changes, sendingMessages, hasRemotes } = tools;
  const { tag, deleteTag } = sendingMessages.menus;
  const sending: MenuEntries = [
    { label: tag, detail: 'push', run: () => void changes.pushTag(name) },
  ];
  const deleting: MenuEntries = [
    {
      label: deleteTag,
      detail: 'push --delete',
      isDangerous: true,
      run: () => void changes.deleteRemoteTag(name),
    },
  ];
  return [
    { label: messages.branchHere, run: () => void changes.createBranch(commit) },
    ...(hasRemotes === true ? sending : []),
    null,
    { label: messages.deleteTag, isDangerous: true, run: () => void changes.deleteTag(name) },
    ...(hasRemotes === true ? deleting : []),
  ];
}

export function stashEntries({ commit, message }: Of<'stash'>, tools: MenuTools): MenuEntries {
  const { messages, changes, isPaused } = tools;
  const taking: MenuEntries = [
    { label: messages.pop, detail: 'pop', run: () => void changes.popStash(commit) },
    { label: messages.apply, detail: 'apply', run: () => void changes.applyStash(commit) },
  ];
  return [
    ...(isPaused === true ? [] : taking),
    null,
    {
      label: messages.dropStash,
      isDangerous: true,
      run: () => void changes.dropStash(commit, message),
    },
  ];
}

export function workTreeEntries(subject: Of<'work_tree'>, tools: MenuTools): MenuEntries {
  const { messages, changes, openRepository } = tools;
  const { folder, isCurrent } = subject;
  return isCurrent === true
    ? []
    : [
        { label: messages.openFolder, run: () => openRepository(folder) },
        null,
        {
          label: messages.removeFolder,
          detail: 'worktree remove',
          isDangerous: true,
          run: () => void changes.removeWorkTree(folder),
        },
      ];
}
