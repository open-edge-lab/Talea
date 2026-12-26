import { useMessages } from '../i18n/language';
import { useChanges, useWorkspace, useWorkspaceState } from '../workspace/context';
import { type MenuEntries, type MenuSubject, tidy } from './menu-subject';

/** Che cosa si può fare con ciò che è stato indicato. */
export function useMenuEntries(subject: MenuSubject): MenuEntries {
  const { menus: messages } = useMessages().changing;
  const { openRepository } = useWorkspace();
  const changes = useChanges();
  const isPaused = useWorkspaceState(
    ({ status }) => status?.kind === 'ready' && status.value.paused !== null,
  );
  const hasLocal = useWorkspaceState(
    ({ references }) =>
      subject.kind === 'remote_branch' &&
      references.kind === 'ready' &&
      references.value.branches.some(({ name }) => name === subject.name),
  );
  const open = (folder: string) => void openRepository(folder);
  const branchHere = (commit: string) => ({
    label: messages.branchHere,
    run: () => void changes.createBranch(commit),
  });

  switch (subject.kind) {
    case 'local_branch': {
      const { name, commit, isCurrent } = subject;
      const elsewhere = isCurrent === false && isPaused === false;
      return tidy([
        ...(elsewhere === true
          ? [
              {
                label: messages.switchTo(name),
                detail: 'switch',
                run: () => void changes.switchTo(name),
              },
            ]
          : []),
        null,
        branchHere(commit),
        ...(isCurrent === false
          ? [
              {
                label: messages.openElsewhere,
                detail: 'worktree',
                run: () => void changes.addWorkTree({ kind: 'local', name }, open),
              },
            ]
          : []),
        null,
        { label: messages.rename, run: () => void changes.renameBranch(name) },
        ...(isCurrent === false
          ? [
              {
                label: messages.delete,
                isDangerous: true,
                run: () => void changes.deleteBranch(name),
              },
            ]
          : []),
      ]);
    }
    case 'remote_branch': {
      const { remote, name, commit } = subject;
      const switching = {
        label: hasLocal === true ? messages.switchTo(name) : messages.track(name),
        detail: 'switch',
        run: () => void changes.switchToRemote(remote, name),
      };
      return tidy([
        ...(isPaused === true ? [] : [switching]),
        null,
        branchHere(commit),
        ...(hasLocal === true
          ? []
          : [
              {
                label: messages.openElsewhere,
                detail: 'worktree',
                run: () => void changes.addWorkTree({ kind: 'remote', remote, name }, open),
              },
            ]),
      ]);
    }
    case 'tag':
      return [
        branchHere(subject.commit),
        null,
        {
          label: messages.deleteTag,
          isDangerous: true,
          run: () => void changes.deleteTag(subject.name),
        },
      ];
    case 'stash': {
      const { commit, message } = subject;
      return tidy([
        ...(isPaused === true
          ? []
          : [
              { label: messages.pop, detail: 'pop', run: () => void changes.popStash(commit) },
              {
                label: messages.apply,
                detail: 'apply',
                run: () => void changes.applyStash(commit),
              },
            ]),
        null,
        {
          label: messages.dropStash,
          isDangerous: true,
          run: () => void changes.dropStash(commit, message),
        },
      ]);
    }
    case 'work_tree':
      return subject.isCurrent === true
        ? []
        : [
            { label: messages.openFolder, run: () => open(subject.folder) },
            null,
            {
              label: messages.removeFolder,
              detail: 'worktree remove',
              isDangerous: true,
              run: () => void changes.removeWorkTree(subject.folder),
            },
          ];
    case 'commit': {
      const { commit } = subject;
      return tidy([
        branchHere(commit),
        { label: messages.tagHere, run: () => void changes.createTag(commit) },
        null,
        ...(isPaused === true
          ? []
          : [
              {
                label: messages.detach,
                detail: 'checkout',
                run: () => void changes.switchToCommit(commit),
              },
            ]),
      ]);
    }
  }
}
