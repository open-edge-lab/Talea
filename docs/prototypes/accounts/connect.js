// Collegare e scollegare un account: un codice da scrivere sul sito, nessuna password dentro Talea.
'use strict';

(() => {
  const { element, icon, ask, field } = Prototype;
  const find = (selector) => document.querySelector(selector);
  const CODE = 'WDJB-MJHT';
  const listeners = [];

  /** Chi deve ridisegnarsi quando si collega o si scollega un account. */
  Prototype.whenAccountChanges = (listener) => listeners.push(listener);
  const announce = () => {
    drawButton();
    Prototype.refreshPictures();
    for (const listener of listeners) {
      listener();
    }
  };

  function use(name) {
    Prototype.useService(name);
    find('#service').value = name ?? '';
    announce();
  }

  // Collegare ---------------------------------------------------------------------------------

  /** Il codice si scrive sul sito, dove l'utente vede a chi sta dando accesso e a che cosa. */
  function askCode(name, onDone) {
    const { name: title, codeAt } = Prototype.SERVICES[name];
    let timer = 0;
    const status = element('p', { class: 'waiting', role: 'status' }, 'Aspetto che tu scriva il codice');
    const form = element(
      'form',
      {
        onsubmit: (event) => {
          event.preventDefault();
          Prototype.say(`Codice copiato. Nella versione vera si apre ${codeAt}`);
          status.textContent = `Aspetto la conferma da ${title}`;
          clearTimeout(timer);
          timer = setTimeout(() => {
            dialog.close();
            use(name);
            Prototype.say(`${title} collegato come ${Prototype.loginOf(Prototype.ME)}`);
            onDone?.();
          }, 2200);
        },
      },
      element('h2', {}, `Collega ${title}`),
      element('p', {}, 'Scrivi questo codice nella pagina che si apre, e conferma lì.'),
      element('output', { class: 'device-code', 'aria-label': 'Codice da scrivere' }, CODE),
      status,
      element('p', { class: 'hint' }, `Talea non vede mai la tua password. Riceve un permesso che puoi togliere quando vuoi, da qui o da ${title}, e lo tiene nel portachiavi del PC.`),
      element('div', { class: 'answers' }, element('button', { type: 'button', class: 'button', onclick: () => dialog.close() }, 'Non ora'), element('button', { type: 'submit', class: 'button strong' }, icon('external', 'small'), `Copia il codice e apri ${title}`)),
    );
    const dialog = element('dialog', { 'aria-label': `Collega ${title}` }, form);
    dialog.addEventListener('close', () => (clearTimeout(timer), dialog.remove()));
    document.body.append(dialog);
    dialog.showModal();
    form.querySelector('[type="submit"]').focus();
  }

  /** Un GitLab aziendale non conosce Talea, e un'organizzazione su GitHub può non approvarla: lì serve un token creato a mano. */
  const askToken = () =>
    ask({
      title: 'Collega con un token personale',
      content: [
        element('p', {}, 'Per un server GitLab aziendale, o per i progetti di un’organizzazione che su GitHub non ha approvato Talea.'),
        field('Indirizzo', { name: 'address', placeholder: 'https://gitlab.example.com' }),
        field('Token personale', { name: 'token', type: 'password' }),
        element('p', { class: 'hint' }, 'Si crea sul sito, fra le impostazioni del tuo profilo. Permessi: api e write_repository su GitLab; repo, workflow e read:org su GitHub.'),
      ],
      yes: 'Collega',
      no: 'Non ora',
      onYes: (form) => {
        if (/^https:\/\/\S+$/.test(form.get('address').trim()) === false) {
          return 'Scrivi un indirizzo che inizia con https://.';
        }
        if (form.get('token') === '') {
          return 'Scrivi il token.';
        }
        use(/^https:\/\/github\.com(\/|$)/.test(form.get('address').trim()) ? 'github' : 'gitlab');
        Prototype.say(`Server collegato come ${Prototype.loginOf(Prototype.ME)}`);
        return undefined;
      },
    });

  Prototype.askConnect = askCode;

  // Il pulsante nella barra -------------------------------------------------------------------

  const button = find('#account');

  function drawButton() {
    const service = Prototype.service();
    const text = service === null ? 'Collega un account' : `${Prototype.ME}, su ${service.name}`;
    button.replaceChildren(service === null ? icon('person') : Prototype.pictureOf(Prototype.ME));
    button.title = text;
    button.setAttribute('aria-label', text);
  }

  function disconnect() {
    const { name } = Prototype.service();
    use(null);
    Prototype.say(`${name} scollegato: il permesso è stato tolto anche dal portachiavi`);
  }

  button.addEventListener('click', () => {
    const { right, bottom } = button.getBoundingClientRect();
    const service = Prototype.service();
    const other = [
      { label: 'Collega GitHub…', detail: 'github.com', run: () => askCode('github') },
      { label: 'Collega GitLab…', detail: 'gitlab.com', run: () => askCode('gitlab') },
      { label: 'Con un token personale…', detail: 'anche un server aziendale', run: askToken },
    ];
    if (service === null) {
      Prototype.openMenu(right, bottom + 4, 'Nessun account collegato', other);
      return;
    }
    Prototype.openMenu(right, bottom + 4, `${Prototype.loginOf(Prototype.ME)}, su ${service.site}`, [
      ...other.filter(({ label }) => label !== `Collega ${service.name}…`),
      null,
      { label: `Scollega ${service.name}`, tone: 'removed', run: disconnect },
    ]);
  });

  // Il selettore in basso serve solo al prototipo -----------------------------------------------

  const select = find('#service');
  select.append(...[['', 'nessuno, come oggi'], ['github', 'GitHub'], ['gitlab', 'GitLab']].map(([value, label]) => element('option', { value }, label)));
  select.addEventListener('change', () => use(select.value === '' ? null : select.value));
  drawButton();
})();
