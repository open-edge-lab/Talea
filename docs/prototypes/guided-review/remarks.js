// Un'osservazione dell'LLM accanto alla riga a cui si riferisce: la si tiene, la si riscrive o la si scarta.
'use strict';

(() => {
  const { element, icon } = Prototype;
  const { guide } = Prototype;

  /** Il colore non basta: ogni tipo ha anche un segno e un nome. */
  const KINDS = {
    problem: ['warning', 'removed', 'Problema', 'problemi'],
    doubt: ['question', 'changed', 'Dubbio', 'dubbi'],
    hint: ['note', 'muted', 'Suggerimento', 'suggerimenti'],
  };
  const ORDER = Object.keys(KINDS);

  const signOf = (kind, title) => {
    const [glyph, tone, name] = KINDS[kind];
    const node = icon(glyph, 'small');
    node.classList.add(tone);
    return element('span', { class: 'mark', title: title ?? name }, node);
  };

  /** Per esempio «1 problema, 2 dubbi», dal più serio. */
  Prototype.countOf = (remarks) =>
    ORDER.map((kind) => [kind, remarks.filter((remark) => remark.kind === kind).length])
      .filter(([, count]) => count > 0)
      .map(([kind, count]) => `${count} ${count === 1 ? KINDS[kind][2].toLowerCase() : KINDS[kind][3]}`)
      .join(', ');

  Prototype.worstOf = (remarks) => {
    const kind = ORDER.find((known) => remarks.some((remark) => remark.kind === known));
    return kind === undefined ? null : signOf(kind, Prototype.countOf(remarks));
  };

  const link = (label, run) => element('button', { type: 'button', class: 'link', onclick: run }, label);

  function answers({ id }, decision) {
    const isKept = decision === 'kept';
    return element(
      'div',
      { class: 'remark-answers' },
      element('button', { type: 'button', class: isKept ? 'button small is-kept' : 'button small', 'aria-pressed': String(isKept), onclick: () => guide.decide(id, 'kept') }, isKept && icon('check', 'small'), isKept ? 'Da inviare' : 'Tieni'),
      element('button', { type: 'button', class: 'button small', onclick: () => guide.decide(id, 'dropped') }, 'Scarta'),
    );
  }

  Prototype.remarkCard = (remark, { decisions, comments }) => {
    const [, , name] = KINDS[remark.kind];
    const decision = decisions.get(remark.id);
    if (guide.isSolved(remark.id)) {
      return element('div', { class: 'remark is-short' }, icon('check', 'small'), 'Risolto dagli ultimi commit: ora la soglia si copia dalla zona.');
    }
    if (decision === 'dropped') {
      return element('div', { class: 'remark is-short' }, `${name} scartato.`, link('Riprendilo', () => guide.decide(remark.id, 'dropped')));
    }
    return element(
      'div',
      { class: 'remark', 'data-remark': remark.id },
      element('p', { class: 'remark-top' }, signOf(remark.kind), element('strong', {}, name), element('span', { class: 'hint' }, remark.criterion)),
      element('p', {}, remark.text),
      decision === 'kept' &&
        element('label', { class: 'field' }, 'Commento da inviare', element('textarea', { rows: 3, oninput: ({ target }) => guide.rewrite(remark.id, target.value) }, comments.get(remark.id))),
      answers(remark, decision),
    );
  };
})();
