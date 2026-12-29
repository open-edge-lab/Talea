// Editor dei conflitti: sopra le due versioni affiancate, sotto il risultato, che si può anche scrivere.
'use strict';

(() => {
  const { element, icon, colored, say } = Prototype;
  const { state, operations } = Prototype.work;
  const find = (selector) => document.querySelector(selector);
  const SIDES = ['ours', 'theirs'];
  /** Una scelta lasciata a metà si ritrova riaprendo il file. */
  const drafts = new Map();
  let opened = null;
  let current = 0;

  const section = element('section', { class: 'conflict-editor', 'aria-label': 'Editor dei conflitti', hidden: true });
  find('.center').append(section);

  const names = () => ({ ours: state.paused.into, theirs: state.paused.from, you: 'te' });
  const draftOf = (path) => {
    if (drafts.has(path) === false) {
      drafts.set(path, Prototype.startChoices(Prototype.conflicting.get(path)));
    }
    return drafts.get(path);
  };

  // Le due versioni ---------------------------------------------------------------------------

  /** Prima riga di ogni parte, da un lato e nel risultato. */
  const starts = (counts) => counts.map((_, index) => 1 + counts.slice(0, index).reduce((sum, count) => sum + count, 0));

  const sideLine = (choices, index, side, line, text, number) => {
    const isTaken = choices.isTaken(index, side, line);
    return element(
      'button',
      { type: 'button', class: 'line can-take', 'aria-pressed': String(isTaken), title: isTaken ? 'Lascia questa riga' : 'Prendi solo questa riga', onclick: () => (choices.toggleLine(index, side, line), draw()) },
      element('span', { class: 'number' }, number),
      element('span', { class: 'text' }, ...colored(text)),
    );
  };

  const plainLine = (text, number) => element('div', { class: 'line' }, element('span', { class: 'number' }, number), element('span', { class: 'text' }, ...colored(text)));

  function sideOf(choices, part, index, side, start) {
    const isClash = part.kind === 'clash';
    const rows = part[side].map((text, line) => (isClash ? sideLine(choices, index, side, line, text, start + line) : plainLine(text, start + line)));
    const tone = isClash ? 'clash' : part.kind === 'joined' && part.from === side ? 'joined' : 'same';
    const take = () => (choices.toggle(index, side), draw());
    return element(
      'div',
      { class: `part ${tone} ${side}`, 'data-part': index },
      isClash &&
        element('label', { class: 'take' }, element('input', { type: 'checkbox', checked: choices.isWhole(index, side), onchange: take }), part[side].length === 0 ? 'Togli queste righe' : 'Prendi queste righe'),
      ...rows,
    );
  }

  // Il risultato ------------------------------------------------------------------------------

  function resultOf(choices, part, index, start) {
    const lines = choices.linesOf(index);
    const isOpen = part.kind === 'clash' && choices.isDecided(index) === false;
    const numbers = element('div', { class: 'numbers', 'aria-hidden': 'true' }, ...numbersFrom(start, lines.length));
    const origin = choices.isWritten(index) ? 'you' : lines[0]?.from;
    const text = element(
      'div',
      {
        class: 'written',
        contenteditable: 'plaintext-only',
        spellcheck: 'false',
        role: 'textbox',
        'aria-multiline': 'true',
        'aria-label': part.kind === 'clash' ? 'Risultato di questo scontro' : 'Risultato',
        'data-hint': isOpen ? 'Da decidere: prendi le righe qui sopra, o scrivi' : false,
        // Mentre si scrive non si ridisegna: il cursore salterebbe, e il clic successivo andrebbe perso.
        oninput: () => (choices.write(index, text.innerText.replace(/\n$/, '')), node.classList.add('is-written'), node.classList.remove('is-open'), renumber(), follow()),
      },
      ...lines.flatMap(({ text: line, from }) => [element('span', { class: from === null ? 'from' : `from ${from}` }, ...colored(line)), '\n']).slice(0, -1),
    );
    const states = [isOpen && 'is-open', choices.isWritten(index) && 'is-written'].filter(Boolean).join(' ');
    const node = element('div', { class: `result-part ${part.kind} ${states}`, 'data-part': index, title: origin === null || origin === undefined || part.kind === 'same' ? false : `Da ${names()[origin]}` }, numbers, text);
    return node;
  }

  const numbersFrom = (start, count) => Array.from({ length: count }, (_, line) => element('span', {}, start + line));

  function renumber() {
    let start = 1;
    for (const node of section.querySelectorAll('.result-part')) {
      const { length } = draftOf(opened).linesOf(Number(node.dataset.part));
      node.querySelector('.numbers').replaceChildren(...numbersFrom(start, length));
      start += length;
    }
  }

  // Tutto insieme -----------------------------------------------------------------------------

  function follow() {
    const left = draftOf(opened).left();
    section.querySelector('.left').textContent = left === 0 ? 'Ogni scontro è deciso.' : left === 1 ? 'Resta uno scontro da decidere.' : `Restano ${left} scontri da decidere.`;
    section.querySelector('.save').disabled = left > 0;
  }

  function draw() {
    const { parts } = Prototype.conflicting.get(opened);
    const choices = draftOf(opened);
    const scroll = [...section.querySelectorAll('.scroll')].map(({ scrollTop }) => scrollTop);
    const [ours, theirs] = SIDES.map((side) => starts(parts.map((part) => part[side].length)));
    const result = starts(parts.map((_, index) => choices.linesOf(index).length));
    const whole = (side) => element('button', { type: 'button', class: 'link', title: 'Dove non si scontrano le due versioni sono già unite', onclick: () => (choices.takeEverywhere(side), draw()) }, 'Prendi tutto');
    section.replaceChildren(
      element(
        'header',
        {},
        element('span', { class: 'path' }, opened),
        element('span', { class: 'steps' }, element('button', { type: 'button', class: 'tool', 'aria-label': 'Scontro precedente', title: 'Scontro precedente', onclick: () => go(-1) }, icon('up', 'small')), element('span', { class: 'position' }), element('button', { type: 'button', class: 'tool', 'aria-label': 'Scontro successivo', title: 'Scontro successivo', onclick: () => go(1) }, icon('down', 'small'))),
        element('button', { type: 'button', class: 'tool', title: 'Toglie le tue scelte su questo file', onclick: () => (choices.restart(), draw()) }, icon('undo', 'small'), element('span', {}, 'Ricomincia')),
        element('button', { type: 'button', class: 'tool', onclick: close }, icon('close', 'small'), element('span', {}, 'Torna al grafo')),
      ),
      element('div', { class: 'heads' }, ...SIDES.map((side) => element('div', { class: side }, icon('branch'), element('strong', {}, names()[side]), element('span', { class: 'distance' }, side === 'ours' ? 'il tuo branch' : 'quello che unisci'), whole(side)))),
      element('div', { class: 'scroll versions-pane code' }, ...parts.map((part, index) => element('div', { class: `pair-of-parts ${part.kind}` }, sideOf(choices, part, index, 'ours', ours[index]), sideOf(choices, part, index, 'theirs', theirs[index])))),
      element('div', { class: 'heads result-head' }, element('div', {}, icon('check'), element('strong', {}, 'Risultato'), element('span', { class: 'distance' }, 'puoi scriverci'))),
      element('div', { class: 'scroll result-pane code' }, ...parts.map((part, index) => resultOf(choices, part, index, result[index]))),
      element('footer', {}, element('span', { class: 'left', role: 'status' }), element('button', { type: 'button', class: 'button strong save', onclick: save }, 'Salva e segna come risolto')),
    );
    for (const [index, pane] of [...section.querySelectorAll('.scroll')].entries()) {
      pane.scrollTop = scroll[index] ?? 0;
    }
    mark();
    follow();
  }

  /** Lo scontro di cui si parla si vede sopra e sotto. */
  function mark() {
    const { clashes } = draftOf(opened);
    section.querySelector('.position').textContent = `Scontro ${current + 1} di ${clashes.length}`;
    for (const node of section.querySelectorAll('[data-part]')) {
      node.classList.toggle('is-current', Number(node.dataset.part) === clashes[current]);
    }
  }

  function go(step) {
    const { clashes } = draftOf(opened);
    current = (current + step + clashes.length) % clashes.length;
    mark();
    for (const node of section.querySelectorAll('.is-current')) {
      const pane = node.closest('.scroll');
      const top = node.getBoundingClientRect().top - pane.getBoundingClientRect().top + pane.scrollTop;
      pane.scrollTo({ top: Math.max(0, top - pane.clientHeight / 4), behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth' });
    }
  }

  // Un file eliminato da una parte non ha righe da scegliere.
  function drawDeleted(path, { deletedBy }) {
    const [by, other] = deletedBy === 'theirs' ? [names().theirs, names().ours] : [names().ours, names().theirs];
    const choose = (choice) => () => (operations.resolve(path, choice), next(path));
    section.replaceChildren(
      element('header', {}, element('span', { class: 'path' }, path), element('span', { class: 'steps' }), element('button', { type: 'button', class: 'tool', onclick: close }, icon('close', 'small'), element('span', {}, 'Torna al grafo'))),
      element(
        'div',
        { class: 'deleted' },
        element('p', {}, element('strong', {}, by), ' ha eliminato questo file, ', element('strong', {}, other), ' lo ha cambiato.'),
        element('div', { class: 'answers' }, element('button', { type: 'button', class: 'button', onclick: choose(deletedBy === 'theirs' ? 'ours' : 'theirs') }, 'Tieni il file con le modifiche'), element('button', { type: 'button', class: 'button', onclick: choose(deletedBy) }, 'Eliminalo')),
      ),
    );
  }

  /** Nell'elenco si vede quale file è aperto. */
  function markOpened() {
    for (const row of document.querySelectorAll('.conflict')) {
      row.classList.toggle('is-opened', row.querySelector('.file').dataset.path === opened);
    }
  }

  function open(path) {
    const file = Prototype.conflicting.get(path);
    if (file === undefined) {
      return;
    }
    [opened, current] = [path, 0];
    markOpened();
    section.hidden = false;
    find('.history').hidden = true;
    find('.difference').hidden = true;
    if (file.parts.length === 0) {
      drawDeleted(path, file);
    } else {
      section.replaceChildren();
      draw();
      go(0);
    }
  }

  function close() {
    opened = null;
    markOpened();
    section.hidden = true;
    find('.history').hidden = false;
  }

  const unresolved = () => state.paused?.conflicts.filter(({ choice }) => choice === null) ?? [];

  /** Dopo un file si passa a quello che manca, senza tornare all'elenco. */
  function next(path) {
    const [following] = unresolved();
    if (following === undefined) {
      close();
      say('I conflitti sono risolti: completa l’unione dalla barra in alto');
      return;
    }
    say(`${path.split('/').at(-1)} risolto`);
    open(following.path);
  }

  function save() {
    if (section.querySelector('.save')?.disabled === false) {
      const path = opened;
      operations.resolve(path, 'edited');
      next(path);
    }
  }

  // Un clic sul nome di un file in conflitto apre l'editor. Il resto della riga resta com'è.
  document.addEventListener(
    'click',
    (event) => {
      const file = event.target.closest('.conflict .file');
      if (file !== null) {
        event.stopPropagation();
        open(file.dataset.path);
      }
    },
    true,
  );
  document.addEventListener(
    'keydown',
    (event) => {
      const isNext = event.altKey && event.key === 'ArrowDown';
      if (opened === null || document.querySelector('dialog, .menu') !== null || section.querySelector('.scroll') === null) {
        return;
      }
      if (isNext || (event.altKey && event.key === 'ArrowUp')) {
        event.preventDefault();
        go(isNext ? 1 : -1);
      } else if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
        event.preventDefault();
        event.stopPropagation();
        document.activeElement?.blur();
        save();
      } else if (event.key === 'Escape') {
        event.stopPropagation();
        close();
      }
    },
    true,
  );

  // Il prototipo comincia da un'unione già ferma sui conflitti.
  const main = state.refs.find(({ kind, name }) => kind === 'remote' && name === 'main');
  find('#scenario').value = 'none';
  find('#scenario').dispatchEvent(new Event('change'));
  operations.merge({ ...main, name: 'main' }, true);
  state.paused = { ...state.paused, from: 'main', conflicts: [...Prototype.conflicting].map(([path, { about }]) => ({ path, about, choice: null })) };
  operations.resolve('', null);
  find('.toast').hidden = true;
  open('config/zones.yaml');
})();
