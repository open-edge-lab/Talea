import type { MenuEntries, MenuSubject } from './menu-subject';
import type { MenuTools } from './use-menu-entries';

/** Che cosa si può fare con un remoto. */
export function remoteEntries(
  { name }: Extract<MenuSubject, { kind: 'remote' }>,
  { messages, remoteMessages, changes }: MenuTools,
): MenuEntries {
  const { settings, receive } = remoteMessages;
  return [
    { label: receive.fetch, detail: 'fetch', run: () => void changes.fetch(name) },
    null,
    { label: messages.rename, run: () => void changes.renameRemote(name) },
    { label: settings.address.menu, run: () => void changes.changeRemoteUrl(name) },
    {
      label: settings.removeRemote.menu,
      isDangerous: true,
      run: () => void changes.removeRemote(name),
    },
  ];
}
