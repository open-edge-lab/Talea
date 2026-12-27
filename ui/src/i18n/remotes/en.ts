import type { RemoteMessages } from './messages';

export const remotesEn: RemoteMessages = {
  receive: {
    button: 'Fetch',
    hint: 'Asks the remote whether there is anything new. Branches and files do not change',
    more: 'Other ways to receive',
  },
  interrupt: 'Interrupt',
  receiving: {
    preparing: 'Asking',
    moving: 'Downloading',
    assembling: 'Assembling',
    writing_files: 'Writing files',
  },
  notices: {
    fetched: 'Downloaded: branches and files did not change.',
    nothingChanged: 'Nothing changed.',
    interrupted: 'Interrupted: nothing changed.',
    retry: 'Try again',
  },
  questions: {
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
