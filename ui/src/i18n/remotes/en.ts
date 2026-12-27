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
    nothingChanged: 'Nothing changed.',
    interrupted: 'Interrupted: nothing changed.',
    retry: 'Try again',
    pulled: (from, commits) =>
      `${commits === 1 ? 'One commit' : `${commits} commits`} received from ${from}`,
    withdrawn: (commits) =>
      commits === 1
        ? 'The one that is gone from the remote has left your branch too.'
        : 'Those that are gone from the remote have left your branch too.',
    upToDate: 'You already have everything there is in the remote',
    pulledElsewhere:
      'You moved to another branch in the meantime: the new commits were downloaded, not merged.',
    pullAbandoned: 'Pull undone: branch and files are back as they were',
    automatic: (isOn) =>
      isOn === true
        ? 'Talea checks the remote every 5 minutes, while you are looking at it'
        : 'The remote is checked only when you ask',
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
