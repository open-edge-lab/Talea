import type { RemoteMessages } from './messages';

export const remotesEn: RemoteMessages = {
  receive: {
    button: 'Pull',
    hint: 'Asks the remote whether there is anything new, and merges it',
    behind: (count) => (count === 1 ? '1 commit to receive' : `${count} commits to receive`),
    more: 'Other ways to receive',
    merge: 'Receive and merge',
    rebase: 'Receive and put your commits after',
    fetch: 'Download without merging',
    stopAutomatic: 'Stop checking every 5 minutes',
    startAutomatic: 'Check by itself every 5 minutes',
  },
  interrupt: 'Interrupt',
  receiving: {
    preparing: 'Asking',
    moving: 'Downloading',
    assembling: 'Assembling',
    writing_files: 'Writing files',
    joining: 'Merging',
  },
  notices: {
    fetched: 'Downloaded: branches and files did not change.',
    interrupted: 'Interrupted: nothing changed.',
    retry: 'Try again',
    pulled: (from, commits) =>
      `${commits === 1 ? 'One commit' : `${commits} commits`} received from ${from}`,
    withdrawn: (commits) =>
      commits === 1
        ? 'The one that is gone from the remote has left your branch too.'
        : 'Those that are gone from the remote have left your branch too.',
    notWritten: (branches) =>
      branches === 1
        ? 'One branch is not up to date: the reason is beside the remote.'
        : `${branches} branches are not up to date: the reason is beside the remote.`,
    upToDate: 'Your branch already has everything there is in the remote',
    othersMissing:
      'The other branches and the tags did not arrive: to get them, use “Download without merging”.',
    pulledElsewhere:
      'You moved to another branch in the meantime: the new commits were downloaded, not merged.',
    pullAbandoned: 'Pull undone: branch and files are back as they were',
    automatic: (isOn) =>
      isOn === true
        ? 'Talea checks the remote every 5 minutes, while you are looking at it'
        : 'The remote is checked only when you ask',
  },
  settings: {
    no: 'Not now',
    nothingYet: 'nothing yet',
    leftOut: (count) => `${count} not downloaded`,
    othersLeftOut: (count) => `And ${count} more.`,
    whyLeftOut: ({ name, isTag, why }) => {
      const subject = isTag === true ? `The tag “${name}”` : `“${name}”`;
      switch (why.kind) {
        case 'not_allowed':
          return `${subject} is not downloaded: on this computer a file cannot have that name.`;
        case 'too_long':
          return `${subject} is not downloaded: on this computer the path of its file would be too long.`;
        case 'not_written':
          return `${subject} is not up to date: its file cannot be written. Another program may be holding it. Talea will try again next time.`;
        case 'same_file':
          return `${subject} is not downloaded: this computer cannot tell it from “${why.other}”. To see both, one has to be renamed in the remote.`;
        case 'in_place_of':
          return `${subject} is not downloaded: this computer cannot tell it from “${why.followed}”, which a branch of yours follows and which is gone from the remote.`;
      }
    },
    gone: 'This remote is gone: only its branches are left',
    addRemote: {
      title: 'Add a remote',
      name: 'Name',
      yes: 'Add and download',
    },
    renameRemote: {
      title: (name) => `Rename the remote ${name}`,
      name: 'New name',
      yes: 'Rename',
    },
    address: {
      menu: 'Change address…',
      title: (name) => `Address of ${name}`,
      explanation: 'You receive from there, and send there. Nothing changes where it was before.',
      onlyReceives: (others) => `You receive from there. You keep sending to ${others}.`,
      alsoSends: (others) =>
        `You receive from there, and send there. You also keep sending to ${others}.`,
      hidden:
        'The previous one contained a password, which is not shown here. Write it if you still need it.',
      label: 'Address',
      example: 'https://github.com/team/project.git',
      hint: 'You can also use git@github.com:team/project.git, or a folder of this PC.',
      problems: {
        empty: 'Write the address.',
        invalid: 'This is not the address of a repository.',
      },
      yes: 'Change',
    },
    removeRemote: {
      menu: 'Remove…',
      title: (name) => `Remove ${name} from this repository?`,
      explanation:
        'Nothing changes there. Its branches disappear from here, and yours stop following them.',
      yes: 'Remove',
    },
    follow: {
      menu: 'Choose what it follows…',
      title: (branch) => `What does ${branch} follow?`,
      explanation: 'It receives new commits from that branch, and sends yours there.',
      branch: 'Remote branch',
      nothing: 'Nothing',
      yes: 'Follow',
    },
  },
  questions: {
    rewritten: {
      title: 'The history of the remote branch was rewritten',
      withdrawn: (commits) =>
        commits === 1
          ? 'This commit, which you had already received, is gone from the remote:'
          : 'These commits, which you had already received, are gone from the remote:',
      hint: (own) =>
        own === 0
          ? 'Removing them here too makes your branch the same as the remote one. Merging would keep them.'
          : 'If your commits go after the new ones, those that were removed do not come back. Merging would bring them back.',
      merge: 'Merge anyway',
      yes: (own) => (own === 0 ? 'Remove them here too' : 'Put mine after the new ones'),
      no: 'Not now',
    },
    account: {
      title: (server) => `${server} asks who you are`,
      user: 'Username',
      as: (user) => `You are connecting as ${user}.`,
      password: 'Password or personal token',
      keep: 'Remember in the keychain of this computer',
      keepUntilClosed: 'Remember until Talea is closed',
      hint: 'Talea hands it to Git: it never ends up in the log, in an address or in a file.',
      exposed:
        'The connection is not encrypted: anyone on the same network could read the password.',
      yes: 'Sign in',
      no: 'Not now',
    },
    passphrase: {
      title: 'Your SSH key is protected',
      explanation: (key) => `The passphrase of ${key} is needed.`,
      label: 'Passphrase',
      hint: 'To avoid writing it every time, add the key to the SSH agent.',
      yes: 'Use the key',
      no: 'Not now',
    },
    unknownServer: {
      title: (server) => `This is the first time you connect to ${server}`,
      explanation: 'Compare its fingerprint with the one the service publishes on its pages:',
      hint: 'If it is different, someone may be in between: do not connect.',
      yes: 'It is the same, connect',
      no: 'Do not connect',
    },
    other: {
      title: 'SSH asks for something',
      hint: 'The server you are connecting to may have written these words: answer only if you expected them.',
      label: 'Answer',
      yes: 'Answer',
      no: 'Not now',
    },
  },
};
