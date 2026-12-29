// Clone con un account collegato: si sceglie dai propri progetti, senza copiare indirizzi.
'use strict';

(() => {
  const { element, icon, field } = Prototype;

  /** [gruppo e nome, descrizione, privato, quando è cambiato] */
  const PROJECTS = [
    ['serra/serra', 'Controllo di irrigazione, luce e temperatura', false, 'oggi'],
    ['serra/firmware', 'Schede dei sensori', false, 'ieri'],
    ['serra/sito', 'Il sito del vivaio', false, '4 giorni fa'],
    ['serra/ordini', 'Ordini e consegne', true, '2 settimane fa'],
    ['giulia-ferri/appunti', '', true, 'un mese fa'],
    ['giulia-ferri/dotfiles', 'Configurazione dei miei PC', false, '3 mesi fa'],
  ];

  function askClone() {
    const service = Prototype.service();
    let chosen = null;
    const address = field(service === null ? 'Indirizzo' : 'Un tuo progetto, o un indirizzo', { name: 'address', placeholder: service === null ? 'https://github.com/gruppo/progetto.git' : 'Cerca, o incolla un indirizzo' });
    const input = address.querySelector('input');
    const folder = field('Dentro la cartella', { name: 'folder', value: 'D:\\Progetti' });
    const place = element('p', { class: 'hint', role: 'status' });
    const list = element('div', { class: 'projects', role: 'listbox', 'aria-label': 'I tuoi progetti' });
    /** Su GitHub le organizzazioni nuove bloccano le app che non hanno approvato: i loro progetti privati non compaiono. */
    const missing =
      service?.name === 'GitHub' &&
      element(
        'p',
        { class: 'hint' },
        'Manca un progetto di un’organizzazione? Chi la gestisce deve prima approvare Talea. ',
        element('button', { type: 'button', class: 'link', onclick: () => Prototype.say('Nella versione vera si apre la pagina di GitHub con le tue organizzazioni') }, 'Chiedi l’approvazione'),
      );

    const nameFrom = (text) => text.trim().replace(/[/\\]+$/, '').replace(/\.git$/, '').split(/[/\\:]/).at(-1);
    const isAddress = (text) => /[:\\]/.test(text);

    function draw() {
      const text = input.value.trim().toLowerCase();
      const found = service === null || isAddress(text) ? [] : PROJECTS.filter(([name, about]) => `${name} ${about}`.toLowerCase().includes(text));
      list.hidden = service === null || isAddress(text);
      if (missing !== false) {
        missing.hidden = list.hidden;
      }
      list.replaceChildren(
        ...found.map(([name, about, isPrivate, changed]) =>
          element(
            'button',
            { type: 'button', class: 'project', role: 'option', 'aria-selected': String(chosen === name), onclick: () => ((chosen = chosen === name ? null : name), draw()) },
            element('span', { class: 'title' }, name, isPrivate && element('span', { class: 'distance' }, ' privato')),
            element('span', { class: 'hint' }, changed),
            about !== '' && element('span', { class: 'hint about' }, about),
          ),
        ),
        ...(found.length === 0 ? [element('p', { class: 'hint' }, 'Nessun tuo progetto con questo nome.')] : []),
      );
      const name = chosen !== null ? nameFrom(chosen) : isAddress(text) ? nameFrom(input.value) : '';
      place.textContent = name === '' ? 'La cartella prende il nome del progetto.' : `Finirà in ${folder.querySelector('input').value.replace(/[/\\]+$/, '')}\\${name}`;
      submit.disabled = name === '';
    }

    const submit = element('button', { type: 'submit', class: 'button strong' }, 'Clona');
    const form = element(
      'form',
      {
        onsubmit: (event) => {
          event.preventDefault();
          dialog.close();
          Prototype.say(`${nameFrom(chosen ?? input.value)} clonato. Nella versione vera ora si apre`);
        },
        oninput: (event) => {
          if (event.target === input) {
            chosen = null;
          }
          draw();
        },
      },
      element('h2', {}, 'Clona un repository'),
      address,
      list,
      missing,
      folder,
      place,
      service === null && element('p', { class: 'hint' }, element('button', { type: 'button', class: 'link', onclick: () => (dialog.close(), Prototype.askConnect('github', askClone)) }, 'Collega un account'), ' per scegliere dai tuoi progetti.'),
      element('div', { class: 'answers' }, element('button', { type: 'button', class: 'button', onclick: () => dialog.close() }, 'Non ora'), submit),
    );
    const dialog = element('dialog', { 'aria-label': 'Clona un repository' }, form);
    dialog.addEventListener('close', () => dialog.remove());
    document.body.append(dialog);
    draw();
    dialog.showModal();
    input.focus();
  }

  const repository = document.querySelector('#repository');
  repository.addEventListener('click', () => {
    const { left, bottom } = repository.getBoundingClientRect();
    const later = () => Prototype.say('Questo c’è già nella versione vera');
    Prototype.openMenu(left, bottom + 4, 'Repository', [
      { label: 'serra', detail: 'D:\\Progetti\\serra', run: later },
      { label: 'sito-vivaio', detail: 'D:\\Progetti\\sito-vivaio', run: later },
      null,
      { label: 'Apri una cartella…', run: later },
      { label: 'Clona un repository…', detail: 'clone', run: askClone },
    ]);
  });

})();
