import type { SendingMessages } from './messages';

export const sendingEn: SendingMessages = {
  button: 'Push',
  hints: {
    nothing: 'Nothing to push',
    publish: 'Publish this branch',
    ahead: (commits, to) => `${commits === 1 ? '1 commit' : `${commits} commits`} to push to ${to}`,
    elsewhere: (remote) => `Push to ${remote}, not where you receive from`,
  },
  more: 'Other ways to push',
  push: 'Push your commits',
  withTags: 'Push the tags too',
  overwrite: 'Overwrite the remote branch…',
  progress: {
    preparing: 'Preparing',
    moving: 'Pushing',
    assembling: 'Finishing',
    writing_files: 'Finishing',
    joining: 'Finishing',
  },
  menus: {
    deleteBranch: (remote) => `Delete from ${remote}…`,
    tag: 'Push to the remote',
    deleteTag: 'Delete from the remote…',
  },
  notices: {
    pushed: (commits, to) => {
      if (commits === null) {
        return `Published to ${to}`;
      }
      return `${commits === 1 ? '1 commit' : `${commits} commits`} pushed to ${to}`;
    },
    tags: (tags) => (tags === 1 ? 'And a tag with them.' : `And ${tags} tags with them.`),
    upToDate: 'The remote already has everything',
    interrupted: 'Interrupted: the remote may already have received the commits.',
    refusedByHook: 'A hook stopped the push. Nothing changed in the remote:',
    refusedInSilence: 'A hook stopped the push without saying why. Nothing changed in the remote.',
    refusedByServer: 'The remote did not accept it:',
    tagPushed: (name, remote) => `Tag ${name} pushed to ${remote}`,
    tagUpToDate: (name, remote) => `${remote} already has the tag ${name}`,
    tagTaken: (name, remote) =>
      `${remote} already has a tag ${name} that leads to another commit. I left it there: others may have downloaded it.`,
    deleted: (name) => `${name} deleted from the remote`,
    alreadyGone: (name) => `${name} was already gone from the remote`,
    changed: (name) =>
      `In the remote ${name} is no longer what you saw: I did not delete it. Have a look and try again.`,
  },
  questions: {
    no: 'Not now',
    publish: {
      title: (branch) => `Publish ${branch}`,
      first: 'This is its first push. From now on Pull and Push will use that remote branch.',
      otherName: (branch, followed) =>
        `${branch} receives from ${followed}, which has another name. To push your commits there write that name, otherwise a new branch is created.`,
      remote: 'Remote',
      name: 'Name in the remote',
      exists: 'It is already there: it will receive the commits it lacks.',
      yes: 'Publish',
    },
    destination: {
      title: 'Check where this goes',
      explanation: (remote, addresses) =>
        addresses === 1
          ? `This repository is set to push to ${remote}, which is here:`
          : `This repository is set to push to ${remote}, which means all of these addresses:`,
      hint: 'If you do not recognize them do not push: whoever prepared the repository could receive your work.',
      yes: 'They are right, push',
      no: 'Do not push',
    },
    pullFirst: {
      title: (commits) =>
        commits === 1
          ? 'The remote has a commit that you do not have'
          : `The remote has ${commits} commits that you do not have`,
      hint: 'Nothing was pushed. They have to be merged with yours first.',
      yes: 'Pull, then push',
    },
    overwrite: {
      title: (to) => `Overwrite ${to}?`,
      ownRewrite:
        'You rewrote commits that were already pushed: the remote still has the earlier versions.',
      nothingLost: 'The remote branch will become the same as yours.',
      lost: (commits) =>
        commits === 1
          ? 'The remote branch will become the same as yours and lose this commit:'
          : 'The remote branch will become the same as yours and lose these commits:',
      hint: 'If someone has pushed something else meanwhile, Talea stops. This cannot be undone: tell those who work on the same branch.',
      merge: 'Merge the two versions instead',
      yes: 'Overwrite the remote',
      no: 'Leave it as it is',
    },
    deleteBranch: {
      title: (name, remote) => `Delete ${name} from ${remote}?`,
      explanation: 'It disappears for everyone. Your local branch, if there is one, stays.',
      onlyThere: (commits) =>
        commits === 1 ? 'This commit is only there:' : `These ${commits} commits are only there:`,
      yes: 'Delete from the remote',
      no: 'Keep it',
    },
    deleteTag: {
      title: (name) => `Delete the tag ${name} from the remote?`,
      explanation: 'Whoever has already downloaded it keeps it. Yours stays.',
      yes: 'Delete from the remote',
      no: 'Keep it',
    },
    andOthers: (commits) => (commits === 1 ? 'and one more' : `and ${commits} more`),
  },
};
