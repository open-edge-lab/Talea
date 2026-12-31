// Creare una chiave: un nome per riconoscerla, e una password solo se la si vuole.
'use strict';

(() => {
  const { element, field } = Prototype;
  const LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  const hint = (text) => element('p', { class: 'hint' }, text);

  const invented = () => Array.from({ length: 43 }, () => LETTERS[Math.floor(Math.random() * LETTERS.length)]).join('');

  /** ssh prova da sola le chiavi con un nome conosciuto. Se è già preso, la nuova vale solo per un server. */
  const isFree = () => Prototype.sshKeys.keys.some(({ file }) => file === 'id_ed25519') === false;

  function create(form, server) {
    const note = form.get('note').trim();
    if (note === '') {
      return 'Scrivi un nome: servirà a riconoscerla fra quelle caricate.';
    }
    if (form.get('password') !== form.get('again')) {
      return 'Le due password non sono uguali.';
    }
    const only = isFree() ? null : (form.get('server') ?? server);
    const file = only === null ? 'id_ed25519' : `id_ed25519_${only.split('.').at(-2)}`;
    const key = { file, kind: 'Ed25519', created: 'adesso', note, only, isProtected: form.get('password') !== '', text: `ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI${invented()} ${note}` };
    Prototype.sshKeys.keys.unshift(key);
    return key;
  }

  /** `onDone` riceve la chiave creata, o niente se si torna indietro. */
  Prototype.newKeyForm = ({ server, onDone }) => {
    const servers = Object.keys(Prototype.KEY_SERVICES);
    const problem = element('p', { class: 'problem', role: 'alert' });
    const where = isFree()
      ? []
      : [
          element('label', { class: 'field' }, 'Per quale server', element('select', { name: 'server' }, ...servers.map((name) => element('option', { value: name, selected: name === (server ?? 'github.com') }, name)))),
          hint('Le altre chiavi restano come sono: per gli altri server si usano ancora quelle.'),
        ];
    const form = element(
      'form',
      {
        onsubmit: (event) => {
          event.preventDefault();
          const made = create(new FormData(form), server);
          if (typeof made === 'string') {
            problem.textContent = made;
          } else {
            onDone(made);
          }
        },
      },
      element('h2', {}, 'Crea una chiave'),
      field('Nome, per riconoscerla sul sito', { name: 'note', value: 'portatile di Giulia', required: true }),
      ...where,
      element('div', { class: 'two' }, field('Password, se la vuoi', { name: 'password', type: 'password' }), field('Ripetila', { name: 'again', type: 'password' })),
      hint('Serve se qualcuno copia i tuoi file: senza password la chiave gli basterebbe. Talea te la chiederà quando ti colleghi, e così il terminale.'),
      problem,
      element('div', { class: 'answers' }, element('button', { type: 'button', class: 'button', onclick: () => onDone(null) }, 'Torna alle chiavi'), element('button', { type: 'submit', class: 'button strong' }, 'Crea la chiave')),
    );
    return form;
  };
})();
