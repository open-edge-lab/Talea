// Differenza di un file locale: si mettono in stage o si scartano interi blocchi o singole righe.
'use strict';

(() => {
  const { element, icon } = Prototype;
  const { state, operations } = Prototype.work;
  const isChange = ({ kind }) => kind === 'plus' || kind === 'minus';

  /** Righe scelte nella differenza aperta, per posizione nel file. */
  let chosen = new Set();
  let anchor = null;

  /** Raggruppa le righe cambiate che si toccano. */
  function blocksOf(rows) {
    const blocks = [];
    for (const row of rows) {
      if (isChange(row) && blocks.at(-1)?.isChange === true) {
        blocks.at(-1).rows.push(row);
      } else {
        blocks.push({ isChange: isChange(row), rows: [row] });
      }
    }
    return blocks;
  }

  const lines = (count) => `${count} ${count === 1 ? 'riga' : 'righe'}`;

  function lineOf(row, choose) {
    if (row.kind === 'fold') {
      return element('div', { class: 'section' }, `${lines(row.count)} uguali`);
    }
    const sign = { plus: '+', minus: '−', same: '' }[row.kind];
    const cells = [element('span', { class: 'number' }, row.before ?? ''), element('span', { class: 'number' }, row.after ?? ''), element('span', {}, sign), element('span', {}, ...Prototype.colored(row.text))];
    if (isChange(row) === false) {
      return element('div', { class: 'line' }, ...cells);
    }
    return element('div', { class: `line ${row.kind}`, role: 'checkbox', tabindex: '0', 'aria-checked': String(chosen.has(row.index)), 'data-row': row.index, onpointerdown: (event) => choose(event, row.index), onkeydown: (event) => event.key === ' ' && choose(event, row.index) }, ...cells);
  }

  Prototype.showLocalDifference = (panel, { path, side }, { onClose, onMove }) => {
    const file = state.files.find((known) => known.path === path);
    const rows = file === undefined ? [] : Prototype.rowsOf(file, side);
    const changes = rows.filter(isChange).map(({ index }) => index);
    chosen = new Set([...chosen].filter((index) => changes.includes(index)));
    if (changes.length === 0) {
      onClose();
      return;
    }
    const render = () => Prototype.showLocalDifference(panel, { path, side }, { onClose, onMove });
    const choose = (event, index) => {
      event.preventDefault();
      if (event.shiftKey && anchor !== null) {
        const [first, last] = [anchor, index].sort((one, other) => one - other);
        for (const change of changes) {
          if (change >= first && change <= last) {
            chosen.add(change);
          }
        }
      } else if (chosen.delete(index) === false) {
        chosen.add(index);
      }
      anchor = index;
      render();
      panel.querySelector(`[data-row="${index}"]`)?.focus({ preventScroll: true });
    };
    const move = (indexes) => Prototype.change(() => (side === 'unstaged' ? operations.stage(path, new Set(indexes)) : operations.unstage(path, new Set(indexes))));
    const verb = side === 'unstaged' ? 'Metti in stage' : 'Togli dallo stage';
    const commands = (indexes, what, labels = { discard: 'Scarta', move: verb }) => [
      side === 'unstaged' && element('button', { type: 'button', class: 'button small', onclick: () => Prototype.askDiscard(file, indexes, what) }, labels.discard),
      element('button', { type: 'button', class: 'button small strong', onclick: () => move(indexes) }, labels.move),
    ];
    const top = panel.querySelector('.code')?.scrollTop ?? 0;
    const block = ({ rows: blockRows }) => {
      const indexes = blockRows.map(({ index }) => index);
      return element('div', { class: 'block' }, element('div', { class: 'block-commands' }, ...commands(indexes, lines(indexes.length))), ...blockRows.map((row) => lineOf(row, choose)));
    };
    const code = element('div', { class: chosen.size === 0 ? 'code' : 'code is-choosing' }, ...blocksOf(rows).flatMap((part) => (part.isChange ? [block(part)] : part.rows.map((row) => lineOf(row, choose)))));
    panel.replaceChildren(
      element(
        'header',
        {},
        element('span', { class: 'path' }, path),
        element('span', { class: 'side' }, side === 'unstaged' ? 'Non in stage' : 'In stage'),
        element('span', { class: 'header-commands' }, ...commands(changes, 'le modifiche al file', { discard: 'Scarta le modifiche', move: side === 'unstaged' ? 'Metti il file in stage' : 'Togli il file dallo stage' })),
        element('button', { type: 'button', class: 'tool', onclick: onClose }, icon('close'), element('span', {}, 'Torna al grafo')),
      ),
      code,
      element(
        'div',
        { class: 'chosen', role: 'status' },
        chosen.size === 0
          ? element('span', { class: 'hint' }, 'Fai clic su una riga per sceglierla, con Maiusc per sceglierne più di una')
          : element('span', { class: 'chosen-count' }, `${lines(chosen.size)} ${chosen.size === 1 ? 'scelta' : 'scelte'}`),
        ...(chosen.size === 0 ? [] : [element('button', { type: 'button', class: 'button small', onclick: () => (chosen.clear(), render()) }, 'Togli la scelta'), ...commands([...chosen], lines(chosen.size))]),
      ),
    );
    code.scrollTop = top;
  };

  Prototype.forgetChosen = () => {
    chosen = new Set();
    anchor = null;
  };
})();
