import type { CloningMessages } from './messages';

export const cloningEn: CloningMessages = {
  button: 'Clone a repository…',
  title: 'Clone a repository',
  danger: (version) =>
    `Git ${version} has known flaws in cloning itself. Update it, or clone only from servers you trust.`,
  address: 'Address',
  projectOrAddress: 'One of your projects, or an address',
  searchExample: 'Search, or paste an address',
  projects: {
    title: 'Your projects',
    private: 'private',
    loading: 'Asking for the list of your projects…',
    none: 'None of your projects has this name.',
    missing:
      'Is a project of an organization missing? Whoever manages it must approve Talea first.',
    askApproval: 'Ask for the approval',
    connect: 'Connect',
    or: 'or',
    toChoose: 'to choose among your projects.',
  },
  parent: 'Inside the folder',
  parentExample: 'Full path of a folder that already exists',
  choose: 'Choose…',
  name: 'With the name',
  place: (folder) => `It will be in ${folder}`,
  yes: 'Clone',
  no: 'Not now',
  interrupt: 'Interrupt',
  connecting: 'Connecting…',
  progress: {
    preparing: 'Asking the server what it holds',
    moving: 'Downloading',
    assembling: 'Putting together what arrived',
    writing_files: 'Writing the files',
    joining: 'Merging',
  },
  interrupted: 'Interrupted: nothing is left on the disk.',
  busy: 'Another clone is in progress: wait until it ends.',
  missing: {
    title: (name) => `${name} is there, but some files are missing`,
    interrupted: 'The whole history arrived. You stopped while the files were being written.',
    refused: 'The whole history arrived, but some files could not be written:',
    hint: 'In the repository they look deleted. To write them, discard those changes.',
    open: 'Open the repository',
  },
};
