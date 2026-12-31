// Da dove si arriva alle chiavi: il menu dell'account, e un server che non accetta quelle che ci sono.
'use strict';

(() => {
  const { element, openMenu } = Prototype;

  /** Nel menu dell'account c'è sempre anche la strada per le chiavi. */
  Prototype.openMenu = (x, y, title, items) => {
    const isAccount = items.some((item) => item?.label?.includes('token personale'));
    const keys = { label: 'Chiavi SSH…', detail: 'per gli indirizzi git@…', run: () => Prototype.openKeys() };
    openMenu(x, y, title, isAccount ? [...items, null, keys] : items);
  };

  /** Pull e Push: con una chiave rifiutata l'errore porta alla soluzione. */
  function failure() {
    const { refusedBy } = Prototype.keysScenario();
    const { keys, accepted } = Prototype.sshKeys;
    const server = refusedBy ?? 'github.com';
    const isAccepted = keys.some(({ file }) => (accepted[server] ?? []).includes(file));
    return isAccepted ? null : server;
  }

  for (const id of ['pull', 'push']) {
    document.querySelector(`#${id} .main`).addEventListener(
      'click',
      (event) => {
        const server = failure();
        if (server === null) {
          return;
        }
        event.stopImmediatePropagation();
        const toast = document.querySelector('.toast');
        const open = () => ((toast.hidden = true), Prototype.openKeys({ refusedBy: server }));
        toast.replaceChildren(`${server} non accetta le chiavi di questo PC.`, element('button', { type: 'button', onclick: open }, 'Chiavi SSH…'));
        toast.hidden = false;
      },
      { capture: true },
    );
  }

  Prototype.startKeys(() => {
    document.querySelector('dialog.keys')?.close();
    Prototype.openKeys({ refusedBy: Prototype.keysScenario().refusedBy ?? null });
  });
  Prototype.openKeys();
})();
