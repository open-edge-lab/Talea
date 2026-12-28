import { nameOfBranch } from '../changes/history-actions';
import type { AnyBranch } from '../generated/api';
import type { MenuEntries, MenuSubject, Relation } from './menu-subject';
import type { MenuTools } from './use-menu-entries';

type BranchSubject = Extract<MenuSubject, { kind: 'local_branch' | 'remote_branch' }>;

/** Che cosa si può fare con un branch. */
export function branchEntries(
  subject: BranchSubject,
  tools: MenuTools,
  relation: Relation,
): MenuEntries {
  const { messages, changes, isPaused, openRepository } = tools;
  const { name, commit } = subject;
  const isLocal = subject.kind === 'local_branch';
  const isCurrent = isLocal === true && subject.isCurrent === true;
  const branch: AnyBranch =
    subject.kind === 'local_branch'
      ? { kind: 'local', name }
      : { kind: 'remote', remote: subject.remote, name };
  // Un branch remoto che ha già quello locale con lo stesso nome porta lì.
  const hasLocal = isLocal === true || tools.localBranches.includes(name);
  const switching = {
    label: hasLocal === true ? messages.switchTo(name) : messages.track(name),
    detail: 'switch',
    run: () =>
      void (subject.kind === 'local_branch'
        ? changes.switchTo(name)
        : changes.switchToRemote(subject.remote, name)),
  };
  const isElsewhere = isCurrent === false;
  const canOpenElsewhere = isElsewhere === true && (isLocal === true || hasLocal === false);
  return [
    ...(isElsewhere === true && isPaused === false
      ? [switching, ...joiningEntries(branch, tools, relation)]
      : []),
    null,
    { label: messages.branchHere, run: () => void changes.createBranch(commit) },
    ...(canOpenElsewhere === true
      ? [
          {
            label: messages.openElsewhere,
            detail: 'worktree',
            run: () => void changes.addWorkTree(branch, openRepository),
          },
        ]
      : []),
    null,
    ...(isLocal === true
      ? [{ label: messages.rename, run: () => void changes.renameBranch(name) }]
      : []),
    ...(isLocal === true && tools.hasRemoteBranches === true
      ? [
          {
            label: tools.remoteMessages.settings.follow.menu,
            detail: 'upstream',
            run: () => void changes.followBranch(name),
          },
        ]
      : []),
    ...(isLocal === true && isElsewhere === true
      ? [
          {
            label: messages.delete,
            isDangerous: true,
            run: () => void changes.deleteBranch(name),
          },
        ]
      : []),
    ...(subject.kind === 'remote_branch'
      ? [
          {
            label: tools.sendingMessages.menus.deleteBranch(subject.remote),
            detail: 'push --delete',
            isDangerous: true,
            run: () => void changes.deleteRemoteBranch(subject.remote, name),
          },
        ]
      : []),
  ];
}

/** Come unire il branch corrente a un altro: solo ciò che cambierebbe qualcosa. */
export function joiningEntries(
  branch: AnyBranch,
  { messages, changes, headName }: MenuTools,
  relation: Relation,
): MenuEntries {
  const name = nameOfBranch(branch);
  const merging = {
    label: messages.merge(name, headName),
    detail: 'merge',
    run: () => void changes.merge(branch),
  };
  if (relation?.behind === 0) {
    // Quello corrente contiene già tutto.
    return [];
  }
  if (relation?.ahead === 0) {
    const moving = {
      label: messages.fastForward(name, headName),
      detail: 'fast-forward',
      run: () => void changes.fastForward(branch),
    };
    return [moving, merging];
  }
  const rebasing = {
    label: messages.rebase(name, headName),
    detail: 'rebase',
    run: () => void changes.rebase(branch),
  };
  return [merging, rebasing];
}
