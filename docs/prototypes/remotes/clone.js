// Clone: indirizzo, cartella e avanzamento. Interrompendo non resta nulla sul disco.
'use strict';

(() => {
  const { element, icon, field } = Prototype;

  /** Nome della cartella, come lo ricava git dall'indirizzo. */
  const nameFrom = (address) =>
    address
      .trim()
      .replace(/[/\\]+$/, '')
      .replace(/\.git$/, '')
      .split(/[/\\:]/)
      .at(-1) ?? '';

  function askClone() {
    const place = element('p', { class: 'hint' });
    const bar = element('div', { class: 'progress', hidden: true }, element('span', {}));
    const phase = element('p', { class: 'hint', role: 'status' });
    const problem = element('p', { class: 'problem', role: 'alert' });
    const address = field('Indirizzo', { name: 'address', placeholder: 'https://github.com/gruppo/progetto.git' });
    const folder = field('Dentro la cartella', { name: 'folder', value: 'D:\\Progetti' });
    const submit = element('button', { type: 'submit', class: 'button strong' }, 'Clona');
    const cancel = element('button', { type: 'button', class: 'button', onclick: () => stop() }, 'Non ora');
    let timer = 0;

    const follow = () => {
      const name = nameFrom(address.querySelector('input').value);
      place.textContent = name === '' ? 'La cartella prende il nome del progetto.' : `Finirà in ${folder.querySelector('input').value.replace(/[/\\]+$/, '')}\\${name}`;
    };
    const stop = () => {
      const wasRunning = timer !== 0;
      clearInterval(timer);
      dialog.close();
      if (wasRunning) {
        Prototype.say('Clone interrotto: la cartella a metà è stata tolta');
      }
    };
    const start = (event) => {
      event.preventDefault();
      const name = nameFrom(address.querySelector('input').value);
      problem.textContent = name === '' ? 'Scrivi l’indirizzo del repository.' : '';
      if (name === '') {
        return;
      }
      let percent = 0;
      submit.disabled = true;
      cancel.textContent = 'Interrompi';
      bar.hidden = false;
      timer = setInterval(() => {
        percent += 2;
        bar.firstChild.style.width = `${percent}%`;
        phase.textContent = percent < 80 ? `Ricevo ${Math.round(percent * 0.6)} MB, ${percent}%` : `Preparo i file, ${percent}%`;
        if (percent >= 100) {
          clearInterval(timer);
          dialog.close();
          Prototype.say(`${name} clonato. Nella versione vera ora si apre`);
        }
      }, 60);
    };

    const form = element(
      'form',
      { onsubmit: start, oninput: follow },
      element('h2', {}, 'Clona un repository'),
      element('div', { class: 'warning' }, icon('warning'), element('p', {}, 'Git 2.37.2 ha falle note proprio nel clone. ', element('strong', {}, 'Aggiornalo'), ', oppure clona solo da server di cui ti fidi.')),
      address,
      folder,
      place,
      bar,
      phase,
      problem,
      element('div', { class: 'answers' }, cancel, submit),
    );
    const dialog = element('dialog', { 'aria-label': 'Clona un repository' }, form);
    dialog.addEventListener('close', () => (clearInterval(timer), dialog.remove()));
    document.body.append(dialog);
    follow();
    dialog.showModal();
    address.querySelector('input').focus();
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
