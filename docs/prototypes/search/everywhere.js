// Ricerca di base: la casella in alto cerca in tutto ciò che ha un nome. Le ricerche più lente si chiedono apposta.
'use strict';

(() => {
  const { element, icon } = Prototype;
  const { state } = Prototype.work;
  const { saved, recent, content, marked, patternOf } = Prototype.search;
  const find = (selector) => document.querySelector(selector);
  const box = find('.search');
  const input = box.querySelector('input');
  const panel = element('div', { class: 'everywhere', role: 'listbox', 'aria-label': 'Risultati', hidden: true });
  box.append(panel);
  let at = 0;

  const isBranch = ({ kind }) => kind === 'local' || kind === 'remote' || kind === 'tag';
  const files = () => [...new Set([...Object.keys(content), ...state.commits.slice(0, 40).flatMap((commit) => Prototype.filesOf(commit).map(([, path]) => path))])].sort();

  /** Tutte le parole, in qualunque ordine: `giulia pioggia` trova anche "pioggia… Giulia". */
  const matcher = (text) => {
    const words = text.toLowerCase().split(/\s+/).filter(Boolean);
    return (...fields) => words.every((word) => fields.some((field) => field.toLowerCase().includes(word)));
  };

  function groups(text) {
    const matches = matcher(text);
    const words = patternOf(text.trim().split(/\s+/).map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|'), { isRegex: true });
    const show = (label) => marked(label, words);
    const advanced = (about, kind) => () => Prototype.openAdvanced({ about, conditions: [{ kind, value: text.trim() }] });
    const commits = state.commits.filter((commit) => commit.kind === 'commit' && (matches(commit.subject, commit.body, commit.author) || (text.length >= 4 && commit.id.startsWith(text.trim()))));
    const names = state.refs.filter((ref) => isBranch(ref) && matches(ref.name)).filter((ref, index, all) => all.findIndex(({ name }) => name === ref.name) === index);
    const paths = files().filter((path) => matches(path));
    const requests = Prototype.service() === null ? [] : Prototype.requests.filter(({ title, number, author }) => matches(title, String(number), author));
    return [
      { title: 'Commit', total: commits.length, all: advanced('commits', 'message'), items: commits.slice(0, 4).map((commit) => ({ glyph: 'commit', label: show(commit.subject), detail: `${commit.author}, ${Prototype.shortDate(commit.time)}`, run: () => Prototype.selectCommit(commit.id) })) },
      { title: 'Branch e tag', total: names.length, items: names.slice(0, 4).map((ref) => ({ glyph: ref.kind === 'tag' ? 'tag' : 'branch', label: show(ref.name), detail: ref.kind === 'remote' ? 'solo nel remoto' : '', run: () => Prototype.selectCommit(ref.target) })) },
      { title: 'File', total: paths.length, items: paths.slice(0, 4).map((path) => ({ glyph: 'file', label: show(path), detail: 'la sua storia', run: () => Prototype.openAdvanced({ about: 'commits', conditions: [{ kind: 'files', value: path }] }) })) },
      { title: Prototype.service()?.many ?? 'Pull request', total: requests.length, items: requests.slice(0, 3).map((request) => ({ glyph: 'request', label: show(request.title), detail: `${Prototype.service().sign}${request.number}`, run: () => [...document.querySelectorAll('.request')].find(({ title }) => title.startsWith(request.title))?.click() })) },
      {
        title: 'Cerca dentro',
        items: [
          { glyph: 'lines', label: ['Le righe dei file che contengono ', element('strong', {}, text.trim())], detail: 'git grep', run: advanced('lines', 'text') },
          { glyph: 'change', label: ['I commit che aggiungono o tolgono ', element('strong', {}, text.trim())], detail: 'log -S', run: advanced('commits', 'change') },
        ],
      },
    ].filter(({ items }) => items.length > 0);
  }

  const waiting = () => [
    { title: 'Salvate', items: saved.map(({ name, query }) => ({ glyph: 'saved', label: [name], detail: '', run: () => Prototype.openAdvanced(structuredClone(query)) })) },
    { title: 'Recenti', items: recent.map((text) => ({ glyph: 'clock', label: [text], detail: '', stays: true, run: () => ((input.value = text), draw()) })) },
    { title: 'Altro', items: [{ glyph: 'filter', label: ['Ricerca avanzata'], detail: 'Ctrl Maiusc F', run: () => Prototype.openAdvanced() }] },
  ];

  let shown = [];
  function draw() {
    const text = input.value;
    const found = text.trim() === '' ? waiting() : groups(text);
    shown = found.flatMap(({ items }) => items);
    at = Math.min(at, shown.length - 1);
    let index = -1;
    const line = (item) => {
      index += 1;
      const mine = index;
      return element('button', { type: 'button', role: 'option', class: 'result', 'aria-selected': String(mine === at), onpointermove: () => mine !== at && ((at = mine), mark()), onclick: () => run(item) }, icon(item.glyph), element('span', { class: 'what' }, ...item.label), element('span', { class: 'hint' }, item.detail));
    };
    panel.replaceChildren(
      ...found.map(({ title, total, items, all }) =>
        element(
          'section',
          {},
          element('h2', {}, title, total !== undefined && element('span', { class: 'distance' }, Prototype.number(total)), all !== undefined && total > items.length && element('button', { type: 'button', class: 'link', onclick: () => (close(), all()) }, 'Vedili tutti')),
          ...items.map(line),
        ),
      ),
    );
    panel.hidden = false;
  }
  const mark = () => panel.querySelectorAll('.result').forEach((node, index) => node.setAttribute('aria-selected', String(index === at)));

  function run(item) {
    item.run();
    if (item.stays !== true) {
      if (input.value.trim() !== '' && recent.includes(input.value.trim()) === false) {
        recent.unshift(input.value.trim());
        recent.length = Math.min(recent.length, 4);
      }
      close();
    }
  }
  function close() {
    panel.hidden = true;
    input.blur();
  }

  input.disabled = false;
  input.placeholder = 'Cerca commit, branch, file, pull request';
  input.setAttribute('aria-label', 'Cerca ovunque');
  input.addEventListener('focus', () => ((at = 0), draw()));
  input.addEventListener('input', () => ((at = 0), draw()));
  input.addEventListener('keydown', (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step !== undefined) {
      event.preventDefault();
      at = (at + step + shown.length) % shown.length;
      mark();
      panel.querySelector('[aria-selected="true"]').scrollIntoView({ block: 'nearest' });
    } else if (event.key === 'Enter' && shown[at] !== undefined) {
      run(shown[at]);
    } else if (event.key === 'Escape') {
      event.stopPropagation();
      close();
    }
  });
  document.addEventListener('pointerdown', (event) => event.target.closest('.search') === null && (panel.hidden = true));
  document.addEventListener('keydown', (event) => {
    if (event.target.closest('input, textarea, select, dialog') !== null) {
      return;
    }
    if (event.key === '/') {
      event.preventDefault();
      input.focus();
    } else if (event.key.toLowerCase() === 'f' && event.shiftKey && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      Prototype.openAdvanced();
    }
  });
})();
