// Richieste di unione: l'elenco fra i riferimenti e il dettaglio a destra.
'use strict';

(() => {
  const { element, icon } = Prototype;
  const { state, operations } = Prototype.work;
  const find = (selector) => document.querySelector(selector);

  const RESULTS = { ok: ['check', 'added', 'riuscito'], failed: ['cross', 'removed', 'non riuscito'], running: ['clock', 'changed', 'in corso'], none: ['clock', 'muted', 'nessun controllo'] };
  const OPINIONS = { approved: ['check', 'added', 'approva'], changes: ['cross', 'removed', 'chiede modifiche'], asked: ['clock', 'muted', 'non ha ancora risposto'], commented: ['check', 'muted', 'ha commentato'] };
  const mark = (name, tone, title) => {
    const node = icon(name, 'small');
    node.classList.add(tone);
    return element('span', { class: 'mark', title }, node);
  };
  const { ME } = Prototype;
  const isWaitingForMe = ({ reviews }) => reviews.some(({ author, opinion }) => author === ME && opinion === 'asked');

  let opened = null;
  const current = () => Prototype.requests.find(({ number }) => number === opened);

  // Elenco ------------------------------------------------------------------------------------

  const section = element('details', { class: 'requests', open: true });
  find('.references .find').after(section);

  const row = (request) => {
    const [name, tone, title] = RESULTS[Prototype.resultOf(request)];
    return element(
      'button',
      { type: 'button', class: request.isDraft ? 'request is-draft' : 'request', 'aria-current': String(request.number === opened), title: `${request.title}, di ${request.author}`, onclick: () => open(request) },
      Prototype.pictureOf(request.author, 'small'),
      element('span', { class: 'title' }, request.title),
      isWaitingForMe(request) && element('span', { class: 'asked', title: 'Aspetta la tua revisione' }),
      mark(name, tone, `Controlli: ${title}`),
      element('span', { class: 'number' }, request.isDraft ? 'bozza' : `${Prototype.service().sign}${request.number}`),
    );
  };

  function drawList() {
    const service = Prototype.service();
    const { requests } = Prototype;
    const create = element('button', { type: 'button', class: 'create', title: `Crea una ${service?.one}`, 'aria-label': `Crea una ${service?.one}`, onclick: (event) => (event.preventDefault(), Prototype.askNewRequest(open)) }, icon('plus', 'small'));
    section.replaceChildren(
      element('summary', {}, icon('chevron', 'small'), service?.many ?? 'Pull request', element('span', { class: 'count' }, service === null ? '' : requests.length), service !== null && create),
      ...(service === null
        ? [element('p', { class: 'invite' }, element('button', { type: 'button', class: 'link', onclick: () => Prototype.askConnect('github') }, 'Collega GitHub'), ' per vederle qui.')]
        : requests.length === 0
          ? [element('p', { class: 'invite' }, 'Nessuna aperta.')]
          : requests.map(row)),
    );
  }

  // Dettaglio ---------------------------------------------------------------------------------

  const panel = element('aside', { class: 'details request-details', 'aria-label': 'Dettaglio della richiesta', hidden: true });
  find('.app').append(panel);

  const heading = (text, total) => element('h2', { class: 'files-heading' }, text, element('span', { class: 'distance' }, total));

  const check = ({ name, result, detail }) => {
    const [glyph, tone, title] = RESULTS[result];
    return element('li', {}, mark(glyph, tone, title), element('span', { class: 'title' }, name), element('span', { class: 'hint' }, detail ?? title));
  };

  const review = ({ author, opinion, text }) => {
    const [glyph, tone, title] = OPINIONS[opinion];
    const isMine = author === ME;
    return element(
      'li',
      {},
      Prototype.pictureOf(author, 'small'),
      element('span', { class: 'title' }, isMine ? 'Tu' : author),
      element('span', { class: 'hint' }, isMine ? { approved: 'hai approvato', changes: 'hai chiesto modifiche', asked: 'non hai ancora risposto', commented: 'hai commentato' }[opinion] : title),
      mark(glyph, tone, title),
      text !== undefined && element('blockquote', {}, text),
    );
  };

  const button = (label, tone, run) => element('button', { type: 'button', class: `button small ${tone}`, onclick: run }, label);

  function actions(request) {
    const isHere = state.head === request.branch;
    const local = state.refs.find(({ kind, name }) => kind === 'local' && name === request.branch);
    const go = () => Prototype.change(() => (operations.switchTo(local ?? state.refs.find(({ kind, name }) => kind === 'remote' && name === request.branch)), drawPanel()));
    const obstacle = Prototype.obstacleTo(request);
    const isMine = request.author === ME;
    const ready = () => {
      Prototype.requests = Prototype.requests.map((other) => (other === request ? { ...request, isDraft: false } : other));
      draw();
    };
    return element(
      'div',
      { class: 'request-actions' },
      isHere ? element('span', { class: 'hint' }, 'Stai lavorando su questo branch') : button('Provala: passa al branch', '', go),
      request.isDraft && isMine ? button('È pronta', '', ready) : button('Unisci…', obstacle === null ? 'strong' : '', () => Prototype.askMerge(request, close)),
      obstacle !== null && element('p', { class: 'obstacle' }, icon('warning', 'small'), element('span', {}, obstacle)),
    );
  }

  function drawPanel() {
    const request = Prototype.service() === null ? undefined : current();
    panel.hidden = request === undefined;
    if (request === undefined) {
      return;
    }
    const { name, sign, checks } = Prototype.service();
    const tip = state.refs.find((ref) => ref.kind === 'remote' && ref.name === request.branch);
    const files = request.files ?? Prototype.filesOf(Prototype.work.byId().get(tip.target));
    const isAsked = request.author !== ME;
    const mine = request.reviews.find(({ author }) => author === ME)?.opinion;
    panel.replaceChildren(
      element('div', { class: 'request-top' }, element('span', { class: 'distance' }, `${sign}${request.number}${request.isDraft ? ', bozza' : ''}`), element('button', { type: 'button', class: 'tool', title: `Apri su ${name}`, onclick: () => Prototype.say(`Nella versione vera si apre su ${name}`) }, icon('external', 'small'), element('span', {}, `Apri su ${name}`)), element('button', { type: 'button', class: 'tool', 'aria-label': 'Chiudi', title: 'Chiudi', onclick: close }, icon('close', 'small'))),
      element('h1', {}, request.title),
      element('p', { class: 'author-line' }, Prototype.pictureOf(request.author), element('span', {}, element('strong', {}, request.author), element('span', { class: 'distance' }, ` ${Prototype.elapsed(request.time)}`), element('br'), element('span', { class: 'mono' }, request.branch), ' verso ', element('span', { class: 'mono' }, request.into))),
      actions(request),
      // Lo riempie il prototipo della revisione guidata.
      ...(Prototype.guideOf?.(request) ?? []),
      ...request.body.split('\n\n').map((text) => element('p', { class: 'body' }, text)),
      heading(checks, request.checks.length),
      element('ul', { class: 'facts-list' }, ...request.checks.map(check)),
      heading('Revisioni', request.reviews.length),
      element('ul', { class: 'facts-list' }, ...request.reviews.map(review)),
      ...(isAsked ? [element('div', { class: 'request-actions' }, mine !== 'approved' && button('Approva', '', () => Prototype.approve(request, draw)), button('Chiedi modifiche…', '', () => Prototype.askChanges(request, draw)))] : []),
      heading(files.length === 1 ? 'File modificato' : 'File modificati', request.size?.files ?? files.length),
      ...files.map(([mode, path, added, removed]) =>
        element('button', { type: 'button', class: 'file', onclick: () => Prototype.say('Nella versione vera si aprono le differenze, come per un commit') }, element('span', { class: `state ${{ A: 'added', M: 'changed', D: 'removed' }[mode]}` }, mode), element('span', { class: 'path' }, path), element('span', { class: 'added mono' }, `+${added}`), removed > 0 && element('span', { class: 'removed mono' }, `−${removed}`)),
      ),
      element('p', { class: 'hint comments' }, request.comments === 0 ? 'Nessun commento.' : `${request.comments} commenti: si leggono su ${name}.`),
    );
  }

  function draw() {
    drawList();
    drawPanel();
  }

  /** Il grafo va all'ultimo commit della richiesta, e il dettaglio la racconta. */
  function open(request) {
    [...document.querySelectorAll('[data-kind="remote"] .open')].find(({ title }) => title === request.branch)?.click();
    opened = request.number;
    draw();
    panel.scrollTop = 0;
  }

  function close() {
    opened = null;
    draw();
  }

  // Un clic altrove riporta al dettaglio del commit.
  document.addEventListener('click', (event) => {
    const isElsewhere = event.target.closest('.rows, .references [data-kind], #go-to-head') !== null;
    if (event.isTrusted && isElsewhere && opened !== null) {
      close();
    }
  });
  document.addEventListener('keydown', (event) => event.key === 'Escape' && document.querySelector('dialog, .menu') === null && opened !== null && close());

  // Dopo un invio si propone il passo successivo, senza insistere.
  const { say } = Prototype;
  Prototype.say = (text, onUndo) => {
    say(text, onUndo);
    const isSent = /inviat[oi] a origin|pubblicato su origin/.test(text);
    if (isSent && Prototype.service() !== null && state.head !== 'main' && Prototype.requests.every(({ branch }) => branch !== state.head)) {
      find('.toast').append(element('button', { type: 'button', onclick: () => ((find('.toast').hidden = true), Prototype.askNewRequest(open)) }, icon('request'), `Crea una ${Prototype.service().one}`));
    }
  };

  Prototype.whenAccountChanges(draw);
  Prototype.redrawRequests = draw;
  // Qui i colleghi non hanno inviato nulla: pull e push hanno già il loro prototipo.
  find('#scenario').value = 'none';
  find('#scenario').dispatchEvent(new Event('change'));
  find('.toast').hidden = true;
  draw();
})();
