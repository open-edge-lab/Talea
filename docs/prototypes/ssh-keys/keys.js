// La finestra delle chiavi: quali ci sono, la parte pubblica pronta da copiare, e dove caricarla.
'use strict';

(() => {
  const { element, icon } = Prototype;
  const hint = (text) => element('p', { class: 'hint' }, text);

  async function copy(text) {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // Aprendo il prototipo da un file il browser può non permetterlo.
    }
  }

  function stateOf(key, server) {
    const tried = Prototype.sshKeys.tried[`${key.file} ${server}`];
    const { login } = Prototype.KEY_SERVICES[server];
    if (tried === 'waiting') {
      return element('span', { class: 'waiting' }, 'Chiedo al server…');
    }
    if (tried === true) {
      return element('span', { class: 'good' }, icon('check', 'small'), `ti riconosce come ${login}`);
    }
    if (tried === false) {
      return element('span', { class: 'bad' }, icon('warning', 'small'), 'non la conosce: caricala, poi riprova');
    }
    return element('span', { class: 'hint' }, 'non ancora provata');
  }

  function serverRow(key, server, redraw) {
    const { name, page } = Prototype.KEY_SERVICES[server];
    const { tried, accepted } = Prototype.sshKeys;
    const id = `${key.file} ${server}`;
    const load = () => {
      copy(key.text);
      // Nel prototipo aprire la pagina vuol dire anche averla caricata.
      accepted[server] = [...(accepted[server] ?? []), key.file];
      delete tried[id];
      redraw();
      Prototype.say(`Chiave copiata. Nella versione vera si apre ${page}`);
    };
    const attempt = () => {
      tried[id] = 'waiting';
      redraw();
      setTimeout(() => {
        tried[id] = (accepted[server] ?? []).includes(key.file);
        redraw();
      }, 900);
    };
    return element(
      'li',
      {},
      element('strong', {}, name),
      stateOf(key, server),
      page === null ? element('span', { class: 'hint' }, 'si carica dal tuo profilo') : element('button', { type: 'button', class: 'button small', title: `Copia la chiave e apri ${page}`, onclick: load }, icon('external', 'small'), 'Copia e apri'),
      element('button', { type: 'button', class: 'button small', onclick: attempt }, 'Prova'),
    );
  }

  function keyItem(key, isOpen, onOpen, redraw) {
    const servers = key.only == null ? Object.keys(Prototype.KEY_SERVICES) : [key.only];
    const heading = element(
      'button',
      { type: 'button', class: 'key-name', 'aria-expanded': String(isOpen), onclick: onOpen },
      icon('key'),
      element('strong', {}, key.file),
      element('span', { class: 'hint' }, `${key.kind}, ${key.created === 'adesso' ? 'creata adesso' : `del ${key.created}`}${key.only == null ? '' : `, solo per ${key.only}`}`),
      key.isProtected === true && element('span', { class: 'hint', title: 'Protetta da una password' }, icon('lock', 'small')),
    );
    if (isOpen === false) {
      return element('li', { class: 'key' }, heading);
    }
    return element(
      'li',
      { class: 'key is-open' },
      heading,
      key.isWeak === true && element('p', { class: 'notice' }, icon('warning', 'small'), 'È troppo debole: GitHub e GitLab non la accettano più. Creane una nuova.'),
      element('p', { class: 'key-label' }, 'Chiave pubblica'),
      element('output', { class: 'public-key', 'aria-label': 'Chiave pubblica' }, key.text),
      element('div', { class: 'copy' }, element('button', { type: 'button', class: 'button strong', onclick: () => (copy(key.text), Prototype.say('Chiave pubblica copiata')) }, icon('copy', 'small'), 'Copia la chiave pubblica'), hint('È fatta per essere data ad altri. Quella privata non si vede mai.')),
      key.isWeak !== true && element('ul', { class: 'servers' }, ...servers.map((server) => serverRow(key, server, redraw))),
    );
  }

  /** `refusedBy` è il server che ha appena detto di no: il motivo per cui si è arrivati qui. */
  Prototype.openKeys = ({ refusedBy = null, isCreating = false } = {}) => {
    const { sshKeys, KEY_SERVICES } = Prototype;
    const view = { isCreating, open: sshKeys.keys[0]?.file ?? null, refusedBy };
    const dialog = element('dialog', { class: 'keys', 'aria-label': 'Chiavi SSH' });
    const createButton = (style, text) => element('button', { type: 'button', class: `button ${style}`, onclick: () => ((view.isCreating = true), draw()) }, icon('plus', 'small'), text);

    const refusal = () => {
      const { name } = KEY_SERVICES[view.refusedBy];
      const isKnown = sshKeys.keys.length > 0;
      const text = isKnown
        ? `${name} non ha accettato le chiavi di questo PC. Su GitLab una chiave può avere una scadenza: carica di nuovo questa, o creane una.`
        : `Per collegarti a ${name} con questo indirizzo serve una chiave, e su questo PC non ce n’è.`;
      return element('p', { class: 'notice', role: 'status' }, icon('warning', 'small'), text);
    };

    const list = () => [
      element('h2', {}, 'Chiavi SSH'),
      view.refusedBy === null ? hint('Servono per gli indirizzi come git@github.com:serra/app.git. La parte pubblica si carica sul servizio. Quella privata non esce mai da questo PC.') : refusal(),
      sshKeys.keys.length === 0
        ? element('div', { class: 'empty' }, icon('key'), element('p', {}, 'Su questo PC non c’è ancora una chiave.'), createButton('strong', 'Crea la prima'))
        : element('ul', { class: 'key-list' }, ...sshKeys.keys.map((key) => keyItem(key, key.file === view.open, () => ((view.open = view.open === key.file ? null : key.file), draw()), draw))),
      element('div', { class: 'answers' }, sshKeys.keys.length > 0 && createButton(sshKeys.keys.every(({ isWeak }) => isWeak === true) ? 'strong' : '', 'Crea una chiave nuova'), element('button', { type: 'button', class: 'button', onclick: () => dialog.close() }, 'Chiudi')),
    ];

    function draw() {
      if (view.isCreating === false) {
        dialog.replaceChildren(...list());
        return;
      }
      const form = Prototype.newKeyForm({
        server: view.refusedBy ?? undefined,
        onDone: (key) => {
          view.isCreating = false;
          if (key !== null) {
            view.open = key.file;
            view.refusedBy = null;
            Prototype.say('Chiave creata. Adesso caricala dove ti serve');
          }
          draw();
        },
      });
      dialog.replaceChildren(form);
      form.querySelector('input').select();
    }

    dialog.addEventListener('close', () => dialog.remove());
    dialog.addEventListener('keydown', (event) => event.key === 'Escape' && event.stopPropagation());
    document.body.append(dialog);
    draw();
    dialog.showModal();
  };
})();
