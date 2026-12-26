// Pannello di dettaglio e differenze di un file.
'use strict';

(() => {
  const { element, icon } = Prototype;
  const STATES = { A: ['added', 'Aggiunto'], M: ['changed', 'Modificato'], D: ['removed', 'Eliminato'] };

  const countsOf = (added, removed) => [
    element('span', { class: 'added mono' }, `+${added}`),
    removed > 0 && element('span', { class: 'removed mono' }, `−${removed}`),
  ];

  const createFile = ([state, path, added, removed], onOpen) => {
    const slash = path.lastIndexOf('/') + 1;
    const [tone, title] = STATES[state];
    return element(
      'button',
      { type: 'button', class: 'file', 'data-path': path, title: `${title}: ${path}`, onclick: () => onOpen(path) },
      element('span', { class: `state ${tone}` }, state),
      element('span', { class: 'path' }, element('span', { class: 'folder' }, path.slice(0, slash)), path.slice(slash)),
      countsOf(added, removed),
    );
  };

  const createFiles = (title, files, onOpen) => {
    const sum = (position) => files.reduce((total, file) => total + file[position], 0);
    return [
      element('h2', { class: 'files-heading' }, title, element('span', { class: 'distance' }, files.length), element('span', { class: 'total' }, countsOf(sum(2), sum(3)))),
      ...files.map((file) => createFile(file, onOpen)),
    ];
  };

  /**
   * I messaggi vanno a capo ogni 72 caratteri: in un pannello stretto le righe si spezzerebbero due
   * volte. I paragrafi tornano interi; elenchi e righe rientrate restano come sono scritti.
   */
  const paragraphs = (body) =>
    body
      .split(/\n{2,}/)
      .filter((block) => block.trim() !== '')
      .map((block) => element('p', { class: 'body' }, block.replace(/\n(?![-*\s]|\d+\.)/g, ' ')));

  Prototype.showChanges = (panel, changes, onOpen) => {
    panel.replaceChildren(
      element('h1', {}, 'Modifiche locali'),
      element('p', { class: 'body' }, 'File cambiati dopo l’ultimo commit. Stage e commit arrivano con la Fase 2.'),
      ...createFiles('In stage', changes.staged, onOpen),
      ...createFiles('Non in stage', changes.unstaged, onOpen),
      ...createFiles('Non tracciati', changes.untracked, onOpen),
    );
    return [...changes.staged, ...changes.unstaged, ...changes.untracked];
  };

  Prototype.showCommit = (panel, commit, { onOpen, onGoTo, onCopy }) => {
    const files = Prototype.filesOf(commit);
    const short = commit.id.slice(0, 7);
    panel.replaceChildren(
      element('h1', {}, commit.subject),
      ...paragraphs(commit.body),
      element(
        'dl',
        { class: 'facts' },
        element('dt', {}, 'Autore'),
        element('dd', {}, commit.author),
        element('dt', {}, 'Data'),
        element('dd', {}, Prototype.fullDate(commit.time), element('span', { class: 'distance' }, ` (${Prototype.elapsed(commit.time)})`)),
        element('dt', {}, 'SHA'),
        element('dd', {}, element('button', { type: 'button', class: 'mono link', title: 'Copia lo SHA completo', onclick: () => onCopy(commit.id) }, short)),
        element('dt', {}, commit.parents.length > 1 ? 'Genitori' : 'Genitore'),
        element(
          'dd',
          {},
          commit.parents.length === 0
            ? 'Nessuno, è il primo commit'
            : commit.parents.flatMap((id, index) => [index > 0 ? ', ' : '', element('button', { type: 'button', class: 'mono link', onclick: () => onGoTo(id) }, id.slice(0, 7))]),
        ),
      ),
      ...createFiles(files.length === 1 ? 'File modificato' : 'File modificati', files, onOpen),
    );
    panel.scrollTop = 0;
    return files;
  };

  // Differenze ------------------------------------------------------------------------------

  const TOKENS = /(\/\*.*?\*\/|\/\/.*|(?:^|\s)#.*)|('[^']*'|`[^`]*`)|\b(export|function|return|const|if|interface|readonly|number|import|from|true|false)\b/g;

  const colored = (text) => {
    const parts = [];
    let end = 0;
    for (const match of text.matchAll(TOKENS)) {
      parts.push(text.slice(end, match.index));
      const kind = match[1] !== undefined ? 'comment' : match[2] !== undefined ? 'string' : 'keyword';
      parts.push(element('span', { class: kind }, match[0]));
      end = match.index + match[0].length;
    }
    return [...parts, text.slice(end)];
  };
  Prototype.colored = colored;

  /** Parole comuni a due righe, nell'ordine: la sottosequenza più lunga. */
  const commonWords = (mine, other) => {
    const lengths = Array.from({ length: mine.length + 1 }, () => new Uint16Array(other.length + 1));
    for (let i = mine.length - 1; i >= 0; i -= 1) {
      for (let j = other.length - 1; j >= 0; j -= 1) {
        lengths[i][j] = mine[i] === other[j] ? lengths[i + 1][j + 1] + 1 : Math.max(lengths[i + 1][j], lengths[i][j + 1]);
      }
    }
    const common = new Set();
    for (let i = 0, j = 0; i < mine.length && j < other.length; ) {
      if (mine[i] === other[j]) {
        common.add(i);
        i += 1;
        j += 1;
      } else if (lengths[i + 1][j] >= lengths[i][j + 1]) {
        i += 1;
      } else {
        j += 1;
      }
    }
    return common;
  };

  /** Evidenzia solo le parole cambiate, quando due righe si somigliano abbastanza. */
  const emphasized = (text, other) => {
    const split = (line) => line.match(/\w+|\s+|[^\w\s]/g) ?? [];
    const words = split(text);
    const common = other === undefined ? new Set() : commonWords(words, split(other));
    const isWord = (word) => /\w/.test(word);
    const longest = Math.max(words.filter(isWord).length, split(other ?? '').filter(isWord).length);
    const shared = words.filter((word, index) => isWord(word) && common.has(index)).length;
    if (shared === 0 || shared < longest / 2) {
      return colored(text);
    }
    const parts = [];
    for (const [index, word] of words.entries()) {
      const isChanged = common.has(index) === false;
      if (parts.at(-1)?.isChanged === isChanged) {
        parts.at(-1).text += word;
      } else {
        parts.push({ isChanged, text: word });
      }
    }
    return parts.flatMap((part) => (part.isChanged ? [element('em', {}, ...colored(part.text))] : colored(part.text)));
  };

  const parse = (patch) => {
    const sections = [];
    let before = 0;
    let after = 0;
    for (const line of patch.trimEnd().split('\n')) {
      const header = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@ ?(.*)$/.exec(line);
      if (header !== null) {
        [before, after] = [Number(header[1]), Number(header[2])];
        sections.push({ title: header[3], groups: [] });
        continue;
      }
      const groups = sections.at(-1).groups;
      const kind = line[0] === '+' ? 'plus' : line[0] === '-' ? 'minus' : 'same';
      const text = line.slice(1);
      if (kind === 'same') {
        groups.push({ same: { text, before: before++, after: after++ } });
      } else {
        if (groups.at(-1)?.minus === undefined || (kind === 'minus' && groups.at(-1).plus.length > 0)) {
          groups.push({ minus: [], plus: [] });
        }
        groups.at(-1)[kind].push({ text, number: kind === 'minus' ? before++ : after++ });
      }
    }
    return sections;
  };

  const cell = (name, ...content) => element('span', { class: name }, ...content);

  const unified = (group) => {
    if (group.same !== undefined) {
      const { text, before, after } = group.same;
      return [element('div', { class: 'line' }, cell('number', before), cell('number', after), cell(''), cell('', ...colored(text)))];
    }
    return [
      ...group.minus.map(({ text, number }, index) => element('div', { class: 'line minus' }, cell('number', number), cell('number'), cell('', '−'), cell('', ...emphasized(text, group.plus[index]?.text)))),
      ...group.plus.map(({ text, number }, index) => element('div', { class: 'line plus' }, cell('number'), cell('number', number), cell('', '+'), cell('', ...emphasized(text, group.minus[index]?.text)))),
    ];
  };

  const sideBySide = (group) => {
    if (group.same !== undefined) {
      const { text, before, after } = group.same;
      return [element('div', { class: 'line' }, cell('number', before), cell(''), cell('', ...colored(text)), cell('number', after), cell(''), cell('', ...colored(text)))];
    }
    return Array.from({ length: Math.max(group.minus.length, group.plus.length) }, (_, index) => {
      const [minus, plus] = [group.minus[index], group.plus[index]];
      const half = (line, name, sign, other) =>
        line === undefined
          ? [cell('number blank'), cell('blank'), cell('blank')]
          : [cell(`number ${name}`, line.number), cell(name, sign), cell(name, ...emphasized(line.text, other?.text))];
      return element('div', { class: 'line' }, half(minus, 'minus', '−', plus), half(plus, 'plus', '+', minus));
    });
  };

  Prototype.showDifference = (panel, path, { isSideBySide, onChangeView, onClose }) => {
    const option = (label, value) => element('button', { type: 'button', 'aria-pressed': String(isSideBySide === value), onclick: () => onChangeView(value) }, label);
    panel.replaceChildren(
      element(
        'header',
        {},
        element('span', { class: 'path' }, path),
        element('span', { class: 'choice' }, option('Unificato', false), option('Affiancato', true)),
        element('button', { type: 'button', class: 'tool', onclick: onClose }, icon('close'), element('span', {}, 'Torna al grafo')),
      ),
      element(
        'div',
        { class: isSideBySide ? 'code side' : 'code' },
        parse(Prototype.diffOf(path)).flatMap(({ title, groups }) => [element('div', { class: 'section' }, title || 'Inizio del blocco'), ...groups.flatMap(isSideBySide ? sideBySide : unified)]),
      ),
    );
  };
})();
