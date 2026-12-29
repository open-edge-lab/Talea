import type { AccountMessages } from './messages';

export const accountsEn: AccountMessages = {
  none: 'No account connected',
  title: 'Connected accounts',
  connect: (service) => `Connect ${service}…`,
  connectAgain: 'Connect again…',
  withToken: 'With a personal token…',
  disconnect: 'Disconnect',
  disconnectFrom: (login, server) => `Disconnect ${login} from ${server}`,
  forgotten: (service) =>
    `Talea has forgotten it. On ${service} the permission lasts until you remove it.`,
  permissions: (service) => `Open the permissions on ${service}`,
  states: {
    until_closed: 'Lasts until Talea closes: this computer has no keychain to keep it in.',
    not_accepted: 'The service does not accept it any more.',
  },
  signIn: {
    title: (service) => `Connect ${service}`,
    instructions: 'Write this code in the page that opens, and confirm there.',
    code: 'Code to write',
    asking: (service) => `Asking ${service} for a code…`,
    waiting: 'Waiting for you to write the code',
    confirming: (service) => `Waiting for ${service} to confirm`,
    privacy: (service) =>
      `Talea never sees your password. It receives a permission, which it keeps in the keychain of the computer and which you can remove at any time on ${service}.`,
    open: (service) => `Copy the code and open ${service}`,
    copyFailed: 'It could not be copied: write it by hand.',
    no: 'Not now',
    refused: (service) => `On ${service} you chose not to give permission.`,
    expired: 'The code is no longer valid: too much time has passed.',
    again: 'Ask for another code',
  },
  token: {
    title: 'Connect with a personal token',
    explanation:
      'For the GitLab server of a company, or for the projects of an organization that has not approved Talea on GitHub.',
    server: 'Address',
    serverExample: 'https://gitlab.example.com',
    token: 'Personal token',
    hint: 'You create it on the site, in the settings of your profile. Permissions: api and write_repository on GitLab; repo, workflow and read:org on GitHub.',
    invalid: 'Write the address of a server, starting with https://.',
    yes: 'Connect',
    no: 'Not now',
  },
};
