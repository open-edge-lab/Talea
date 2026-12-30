// A destra: i capitoli in ordine, i criteri sempre uguali e la revisione che si sta preparando.
'use strict';

(() => {
  const { element, icon, guide, guided } = Prototype;
  const { chapters, criteria, remarksOf, request, rules, later } = guided;

  const panel = element('aside', { class: 'details guide-index', 'aria-label': 'Guida alla pull request', hidden: true });
  document.querySelector('.app').append(panel);

  const button = (label, run, tone = '') => element('button', { type: 'button', class: `button small ${tone}`, onclick: run }, label);
  const heading = (text) => element('h2', { class: 'files-heading' }, text);
  const standing = (remarks) => remarks.filter(({ id }) => guide.isSolved(id) === false);
  const files = (count) => `${count} file`;

  const chapterRow = (chapter, index, now) => {
    const isSeen = now.seen.has(index);
    return element(
      'li',
      {},
      element(
        'button',
        { type: 'button', class: 'chapter-row', 'aria-current': String(index === now.opened), onclick: () => guide.open(index) },
        element('span', { class: isSeen ? 'place is-seen' : 'place' }, isSeen ? icon('check', 'small') : index + 1),
        element('span', { class: 'title' }, chapter.title),
        now.stale.has(index) ? element('span', { class: 'stale' }, 'cambiato') : Prototype.worstOf(standing(remarksOf(chapter))),
        element('span', { class: 'hint size' }, `${files(chapter.count)}, +${chapter.added} −${chapter.removed}`),
      ),
    );
  };

  /** Ogni criterio c'è sempre, anche quando non c'è nulla da dire: così le revisioni si somigliano. */
  const criterionRow = (name) => {
    const own = guide.standing().filter(({ criterion }) => criterion === name);
    const said = own.length === 0 ? 'niente da dire' : Prototype.countOf(own);
    const label = [element('span', { class: 'title' }, name), element('span', { class: 'hint' }, said), Prototype.worstOf(own)];
    return element('li', {}, own.length === 0 ? element('span', { class: 'criterion' }, ...label) : element('button', { type: 'button', class: 'criterion', onclick: () => Prototype.showRemark(own[0]) }, ...label));
  };

  function news(now) {
    if (now.phase === 'failed') {
      return element('div', { class: 'news', role: 'status' }, element('p', {}, `${Prototype.llm.current().name} ha smesso di rispondere. I capitoli già scritti restano.`), button('Riprova', () => (guide.fail(false), guide.resume())));
    }
    if (now.stale.size > 0) {
      return element('div', { class: 'news', role: 'status' }, element('p', {}, `${request.author} ha inviato ${later.commits} commit. Cambiano ${now.stale.size} capitoli, gli altri restano visti.`), button('Riscrivi quei due', guide.update));
    }
    return null;
  }

  const progress = (now) => {
    if (now.phase === 'reading') {
      const text = now.written === 0 ? `Legge ${files(request.size.files - 3)}` : `Scrive i capitoli: ${now.written} finora`;
      return element('div', { class: 'guide-progress', role: 'status' }, element('progress'), element('p', { class: 'hint' }, text, ' ', element('button', { type: 'button', class: 'link', onclick: guide.interrupt }, 'Interrompi')));
    }
    return now.phase === 'ready' && element('div', { class: 'guide-progress' }, element('progress', { max: chapters.length, value: now.seen.size }), element('p', { class: 'hint' }, `${now.seen.size} capitoli visti su ${chapters.length}`));
  };

  function mine() {
    const kept = guide.kept().length;
    const undecided = guide.undecided().length;
    const left = undecided === 0 ? '' : `, ${undecided} da decidere`;
    return [heading('La tua revisione'), element('p', { class: 'hint' }, `${kept === 0 ? 'Nessun commento' : kept === 1 ? '1 commento' : `${kept} commenti`} da inviare${left}.`), button('Prepara la revisione…', Prototype.askSend)];
  }

  const story = () =>
    element(
      'details',
      { class: 'story' },
      element('summary', {}, icon('chevron', 'small'), 'Come è stata scritta'),
      element('p', {}, `${Prototype.llm.current().model} ha letto ${files(request.size.files - 3)} cambiati e altri 6 del progetto, con le regole di ${rules}.`),
      element('p', {}, 'Talea ha scartato 1 osservazione: citava una riga che non esiste.'),
      element('p', {}, 'Costo: 0,64 $.'),
    );

  function draw(now) {
    panel.hidden = now.isShown === false;
    if (panel.hidden) {
      return;
    }
    const top = panel.scrollTop;
    const isReady = now.phase === 'ready';
    panel.replaceChildren(
      ...[
        element('div', { class: 'request-top' }, element('span', { class: 'distance' }, `Guida alla ${Prototype.nameOfRequest(request).toLowerCase()}`), element('button', { type: 'button', class: 'tool', 'aria-label': 'Chiudi la guida', onclick: guide.leave }, icon('close'))),
        news(now),
        progress(now),
        element('ol', { class: 'chapters' }, ...chapters.slice(0, isReady ? chapters.length : now.written).map((chapter, index) => chapterRow(chapter, index, now))),
        ...(isReady ? [heading('Criteri'), element('ul', { class: 'criteria' }, ...criteria.map(criterionRow)), ...mine(), story()] : []),
      ].filter(Boolean),
    );
    panel.scrollTop = top;
  }
  guide.whenItChanges(draw);

  // Nel dettaglio della pull request ------------------------------------------------------------

  Prototype.guideOf = (shown) => {
    const now = guide.now();
    if (shown.number !== request.number) {
      return [element('p', { class: 'guide-entry' }, button('Revisione guidata…', () => Prototype.say('Nel prototipo la guida c’è solo per la #221')))];
    }
    const { size } = request;
    const isStarted = now.phase !== 'none';
    return [
      element(
        'div',
        { class: 'guide-entry' },
        element('p', {}, element('strong', {}, `${files(size.files)}, `), element('span', { class: 'added' }, `+${Prototype.number(size.added)}`), ' ', element('span', { class: 'removed' }, `−${size.removed}`)),
        element('p', { class: 'hint' }, isStarted ? `${now.seen.size} capitoli visti su ${chapters.length}.` : 'Un LLM la divide in capitoli, in un ordine che si segue. Che cosa inviare lo decidi tu.'),
        isStarted ? button('Riprendi la guida', guide.enter, 'strong') : button('Revisione guidata…', () => Prototype.llm.start(guide.start), 'strong'),
      ),
    ];
  };
})();
