// Ricerca avanzata: una frase in cui si riempiono gli spazi. Ogni condizione aggiunge un pezzo di frase.
'use strict';

(() => {
  const { element, icon } = Prototype;
  const { state } = Prototype.work;
  const { versions } = Prototype.search;

  const authors = () => [...new Set(state.commits.map(({ author }) => author))].sort();
  const branches = () => [...new Set(state.refs.filter(({ kind }) => kind === 'local' || kind === 'tag').map(({ name }) => name))];

  const text = (placeholder) => (value, change) => {
    const node = element('input', { value, placeholder, spellcheck: 'false', autocomplete: 'off', oninput: () => (fit(), change(node.value)) });
    // Lo spazio cresce con le parole: la frase resta una frase.
    const fit = () => (node.size = Math.max(6, (node.value || placeholder).length + 1));
    fit();
    return node;
  };
  const date = (value, change) => element('input', { type: 'date', value, oninput: (event) => change(event.target.value) });
  const oneOf = (items) => (value, change) => element('select', { onchange: (event) => change(event.target.value) }, ...items().map((item) => element('option', { value: item, selected: item === value }, item)));

  /** Come si dice, come si scrive, e che nome ha nel menu. */
  const COMMITS = {
    message: { says: 'che dicono', write: text('parole del messaggio'), offer: 'Parole nel messaggio', short: '' },
    change: { says: 'che aggiungono o tolgono', write: text('un testo'), offer: 'Testo aggiunto o tolto', short: 'testo:' },
    files: { says: 'che cambiano', write: text('src/irrigation'), offer: 'File o cartelle', short: 'file:' },
    author: { says: 'scritti da', write: oneOf(authors), offer: 'Chi li ha scritti', first: () => authors()[0], short: 'di:' },
    since: { says: 'dal', write: date, offer: 'Dal giorno', first: () => '2026-12-01', short: 'dal:' },
    until: { says: 'fino al', write: date, offer: 'Fino al giorno', first: () => '2026-12-30', short: 'al:' },
    branch: { says: 'che si trovano in', write: oneOf(branches), offer: 'In un branch o un tag', first: () => 'main', short: 'in:' },
    merges: { says: (value) => (value === 'only' ? 'e solo le unioni' : 'senza le unioni'), offer: 'Senza le unioni', first: () => 'no', short: 'unioni:' },
  };
  const LINES = {
    text: { says: 'che contengono', write: text('un testo'), short: 'righe:', isFixed: true },
    version: { says: 'come sono', write: oneOf(() => versions), first: () => versions[0], isFixed: true, short: 'in:' },
    files: { says: 'nei file', write: text('src/**'), offer: 'File o cartelle', short: 'file:' },
  };
  const kindsOf = (about) => (about === 'commits' ? COMMITS : LINES);

  Prototype.search.emptyQuery = (about) => ({ about, conditions: about === 'commits' ? [{ kind: 'message', value: '' }] : [{ kind: 'text', value: '' }, { kind: 'version', value: versions[0] }], options: {} });

  /** La stessa ricerca in una riga, da scrivere nella casella in alto. */
  Prototype.search.shortForm = ({ about, conditions }) =>
    conditions
      .filter(({ value }) => value !== '' && value !== versions[0])
      .map(({ kind, value }) => `${kindsOf(about)[kind].short}${/\s/.test(value) && kind !== 'message' ? `"${value}"` : value}`)
      .join(' ');

  Prototype.search.sentenceOf = (query, { onType, onChange }) => {
    const kinds = kindsOf(query.about);
    const change = (conditions) => onChange({ ...query, conditions });
    const piece = (condition) => {
      const { says, write, isFixed } = kinds[condition.kind];
      const type = (value) => {
        condition.value = value;
        onType();
      };
      return element(
        'span',
        { class: write === undefined ? 'piece is-told' : 'piece' },
        element('span', {}, typeof says === 'function' ? says(condition.value) : says),
        write?.(condition.value, type),
        isFixed !== true && element('button', { type: 'button', class: 'forget', title: 'Togli questa condizione', 'aria-label': `Togli: ${typeof says === 'function' ? says(condition.value) : says}`, onclick: () => change(query.conditions.filter((other) => other !== condition)) }, icon('close', 'small')),
      );
    };
    const missing = Object.entries(kinds).filter(([kind, { offer }]) => offer !== undefined && query.conditions.every((condition) => condition.kind !== kind));
    const more = element(
      'button',
      {
        type: 'button',
        class: 'more-conditions',
        onclick: () => {
          const { left, bottom } = more.getBoundingClientRect();
          Prototype.openMenu(left, bottom + 4, 'Aggiungi una condizione', missing.map(([kind, { offer, first }]) => ({ label: offer, run: () => change([...query.conditions, { kind, value: first?.() ?? '' }]) })));
        },
      },
      icon('plus', 'small'),
      'condizione',
    );
    const about = element('select', { class: 'about', 'aria-label': 'Che cosa cercare', onchange: () => onChange(Prototype.search.emptyQuery(about.value)) }, element('option', { value: 'commits', selected: query.about === 'commits' }, 'Commit'), element('option', { value: 'lines', selected: query.about === 'lines' }, 'Righe'));
    return element('div', { class: 'sentence' }, about, ...query.conditions.map(piece), missing.length > 0 && more);
  };
})();
