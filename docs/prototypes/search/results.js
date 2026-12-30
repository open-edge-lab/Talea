// La pagina della ricerca avanzata: la frase, le scelte e ciò che ha trovato. Sta al posto del grafo, e ci si torna con Esc.
'use strict';

(() => {
  const { element, icon } = Prototype;
  const { state } = Prototype.work;
  const { findCommits, findLines, changedLines, patternOf, marked, sentenceOf, shortForm, emptyQuery, formerNames, saved } = Prototype.search;
  const find = (selector) => document.querySelector(selector);
  const MOST = 150;

  const page = element('section', { class: 'advanced', 'aria-label': 'Ricerca avanzata', hidden: true });
  find('.center').append(page);
  let query = emptyQuery('commits');
  let selected = null;

  const valueOf = (kind) => query.conditions.find((condition) => condition.kind === kind)?.value ?? '';
  const count = (number, one, many) => `${Prototype.number(number)} ${number === 1 ? one : many}`;
  const option = (name, label, title) =>
    element('button', { type: 'button', class: 'option mono', title, 'aria-label': title, 'aria-pressed': String(query.options?.[name] === true), onclick: () => ((query = { ...query, options: { ...query.options, [name]: query.options?.[name] !== true } }), draw()) }, label);

  // Risultati ---------------------------------------------------------------------------------

  function commitRow(commit) {
    const words = valueOf('message') === '' ? patternOf('', {}) : patternOf(query.options?.isRegex ? valueOf('message') : valueOf('message').trim().split(/\s+/).join('|'), { ...query.options, isRegex: true });
    const change = valueOf('change');
    const lines = change === '' ? [] : changedLines(commit, patternOf(change, query.options ?? {}));
    return element(
      'li',
      {},
      element(
        'button',
        { type: 'button', class: 'found', 'aria-current': String(commit.id === selected), onclick: () => ((selected = commit.id), Prototype.selectCommit(commit.id), markSelected()), 'data-id': commit.id },
        element('span', { class: 'subject' }, ...marked(commit.subject, words)),
        element('span', { class: 'hint' }, Prototype.pictureOf(commit.author, 'small'), commit.author),
        element('span', { class: 'hint' }, Prototype.shortDate(commit.time)),
        element('span', { class: 'hint mono' }, commit.id.slice(0, 7)),
        ...lines.slice(0, 2).map(({ path, line }) => element('span', { class: `why ${line[0] === '+' ? 'plus' : 'minus'}` }, element('span', { class: 'mono' }, line[0] === '+' ? '+ ' : '− ', ...marked(line.slice(1).trim(), patternOf(change, query.options ?? {}))), element('span', { class: 'hint' }, path))),
      ),
    );
  }
  const markSelected = () => page.querySelectorAll('.found').forEach((node) => node.setAttribute('aria-current', String(node.dataset.id === selected)));

  function commitResults() {
    const found = findCommits(query);
    const former = formerNames[valueOf('files')];
    const rows = [];
    let isRenamed = false;
    for (const commit of found.slice(0, MOST)) {
      if (former !== undefined && isRenamed === false && commit.time < former.until) {
        isRenamed = true;
        rows.push(element('li', { class: 'renamed hint' }, 'Prima di qui il file si chiamava ', element('span', { class: 'mono' }, former.name)));
      }
      rows.push(commitRow(commit));
    }
    const total = state.commits.length;
    return {
      told: found.length === 0 ? 'Nessun commit corrisponde. Togli una condizione, o cerca meno parole.' : `${count(found.length, 'commit', 'commit')} su ${Prototype.number(total)}, dal più recente${found.length > MOST ? `. Vedi i primi ${MOST}` : ''}`,
      list: element('ol', { class: 'found-commits' }, ...rows),
      actions: found.length > 0 && element('button', { type: 'button', class: 'button small', onclick: () => (close(), Prototype.say(`${count(found.length, 'commit evidenziato', 'commit evidenziati')} nel grafo, come con la ricerca di oggi`)) }, 'Mostrali nel grafo'),
    };
  }

  function lineResults() {
    const found = findLines(query);
    const total = found.reduce((sum, { lines }) => sum + lines.length, 0);
    const pattern = patternOf(valueOf('text'), query.options ?? {});
    const history = (path) => () => open({ about: 'commits', conditions: [{ kind: 'files', value: path }], options: {} });
    return {
      told: valueOf('text') === '' ? 'Scrivi che cosa cercare dentro i file.' : total === 0 ? 'Nessuna riga corrisponde.' : `${count(total, 'riga', 'righe')} in ${count(found.length, 'file', 'file')}`,
      list: element(
        'div',
        { class: 'found-lines' },
        ...found.map(({ path, lines }) =>
          element(
            'section',
            {},
            element('h2', {}, element('span', { class: 'mono' }, path), element('span', { class: 'distance' }, lines.length), element('button', { type: 'button', class: 'link', onclick: history(path) }, 'Storia del file')),
            ...lines.map(({ text, number }) => element('button', { type: 'button', class: 'line mono', onclick: () => Prototype.say(`Nella versione vera si apre ${path} alla riga ${number}, nel tuo editor`) }, element('span', { class: 'number' }, number), element('span', {}, ...marked(text, pattern)))),
          ),
        ),
      ),
      actions: false,
    };
  }

  // Pagina ------------------------------------------------------------------------------------

  const results = element('div', { class: 'found-place' });
  const bar = element('div', { class: 'told' });
  const short = element('p', { class: 'short hint' });

  function drawResults() {
    const { told, list, actions } = query.about === 'commits' ? commitResults() : lineResults();
    bar.replaceChildren(element('span', { role: 'status' }, told), ...(actions === false ? [] : [actions]));
    results.replaceChildren(list);
    const written = shortForm(query);
    short.replaceChildren(...(written === '' ? [] : ['Dalla casella in alto: ', element('span', { class: 'mono' }, written)]));
  }

  let timer = 0;
  const later = () => {
    clearTimeout(timer);
    timer = setTimeout(drawResults, 120);
  };

  function draw() {
    const sentence = sentenceOf(query, { onType: later, onChange: (next) => ((query = next), draw()) });
    page.replaceChildren(
      element(
        'header',
        {},
        element('div', { class: 'ask' }, sentence, element('div', { class: 'options' }, option('isExact', 'Aa', 'Distingui maiuscole e minuscole'), option('isRegex', '.*', 'Espressione regolare'))),
        element('div', { class: 'below' }, short, element('button', { type: 'button', class: 'button small', onclick: save }, 'Salva…'), element('button', { type: 'button', class: 'button small', onclick: close }, 'Torna al grafo')),
      ),
      bar,
      results,
    );
    drawResults();
    const empty = [...page.querySelectorAll('.piece input')].find(({ value }) => value === '');
    empty?.focus();
  }

  function save() {
    Prototype.ask({
      title: 'Salvare questa ricerca?',
      content: [element('p', {}, 'La ritrovi nella casella in alto, prima ancora di scrivere.'), element('label', { class: 'field' }, 'Nome', element('input', { name: 'name', value: shortForm(query), autocomplete: 'off' }))],
      yes: 'Salva',
      no: 'Non salvare',
      onYes: (answers) => {
        saved.unshift({ name: answers.get('name').trim() || shortForm(query), query: structuredClone(query) });
        Prototype.say('Ricerca salvata');
      },
    });
  }

  function open(next = emptyQuery('commits')) {
    query = { options: {}, ...next };
    if (query.about === 'lines' && query.conditions.every(({ kind }) => kind !== 'version')) {
      query.conditions = [query.conditions[0], { kind: 'version', value: Prototype.search.versions[0] }, ...query.conditions.slice(1)];
    }
    selected = null;
    find('.app').classList.add('is-searching');
    page.hidden = false;
    draw();
  }
  function close() {
    page.hidden = true;
    find('.app').classList.remove('is-searching');
  }
  Prototype.openAdvanced = open;

  document.addEventListener('keydown', (event) => event.key === 'Escape' && page.hidden === false && document.querySelector('dialog, .menu') === null && close());
  find('#open-advanced').addEventListener('click', () => open());
  find('#service').value = 'github';
  find('#service').dispatchEvent(new Event('change'));
  find('.toast').hidden = true;
})();
