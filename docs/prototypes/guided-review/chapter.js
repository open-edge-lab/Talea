// Al centro: un capitolo alla volta. Prima che cosa cambia, poi le sue righe con le osservazioni accanto.
'use strict';

(() => {
  const { element, icon, guide, guided } = Prototype;
  const { chapters, remarks, later } = guided;

  const section = element('section', { class: 'difference guide', 'aria-label': 'Capitolo della guida', tabindex: '-1', hidden: true });
  document.querySelector('.center').append(section);

  const button = (label, run, tone = '') => element('button', { type: 'button', class: `button small ${tone}`, onclick: run }, label);

  // Differenze --------------------------------------------------------------------------------

  function linesOf(difference) {
    let before = 0;
    let after = 0;
    return difference.split('\n').map((text) => {
      const start = /^@@ -(\d+)(?:,\d+)? \+(\d+)[^@]*@@ ?(.*)$/.exec(text);
      if (start !== null) {
        [before, after] = [Number(start[1]), Number(start[2])];
        return { kind: 'section', text: start[3] };
      }
      const kind = { '+': 'plus', '-': 'minus' }[text[0]] ?? 'same';
      const line = { kind, text: text.slice(1), before: kind === 'plus' ? '' : before, after: kind === 'minus' ? '' : after };
      before += kind === 'plus' ? 0 : 1;
      after += kind === 'minus' ? 0 : 1;
      return line;
    });
  }

  const SIGNS = { plus: '+', minus: '−', same: '' };
  const lineOf = ({ kind, text, before, after }) =>
    kind === 'section'
      ? text !== '' && element('div', { class: 'section' }, text)
      : element('div', { class: `line ${kind === 'same' ? '' : kind}` }, element('span', { class: 'number' }, before), element('span', { class: 'number' }, after), element('span', {}, SIGNS[kind]), element('span', {}, ...Prototype.colored(text)));

  function fileOf({ state, path, added, removed, difference }, now) {
    const shown = now.isUpdated && path.includes('migrations') ? later.migration : difference;
    const own = remarks.filter((remark) => remark.path === path);
    return element(
      'section',
      { class: 'guide-file', 'aria-label': path },
      element('h2', {}, element('span', { class: `state ${{ A: 'added', M: 'changed' }[state]}` }, state), element('span', { class: 'path' }, path), element('span', { class: 'added' }, `+${added}`), removed > 0 && element('span', { class: 'removed' }, `−${removed}`)),
      element(
        'div',
        { class: 'code' },
        ...linesOf(shown).flatMap((line) => [lineOf(line), ...own.filter((remark) => line.kind !== 'section' && remark.line === line.after).map((remark) => Prototype.remarkCard(remark, now))]),
      ),
    );
  }

  // Domande -----------------------------------------------------------------------------------

  function questions(index, now) {
    const { answers } = chapters[index];
    const asked = now.questions.get(index) ?? [];
    const left = answers.filter(([question]) => asked.every((it) => it.question !== question));
    const ask = (question) => {
      const known = answers.find(([text]) => text === question);
      guide.answer(index, question, known?.[1] ?? 'Nel prototipo le risposte sono inventate: prova una delle domande proposte.', known?.[2]);
    };
    return element(
      'section',
      { class: 'questions', 'aria-label': 'Domande' },
      ...asked.map(({ question, text, place }) => element('div', { class: 'answer' }, element('p', { class: 'question' }, question), element('p', {}, text), place !== undefined && element('p', { class: 'mono hint' }, place))),
      element(
        'form',
        {
          class: 'ask',
          onsubmit: (event) => {
            event.preventDefault();
            const question = new FormData(event.target).get('question').trim();
            if (question !== '') {
              ask(question);
            }
          },
        },
        element('input', { name: 'question', placeholder: 'Chiedi qualcosa su questo capitolo', 'aria-label': 'Domanda', autocomplete: 'off' }),
        element('button', { type: 'submit', class: 'button' }, 'Chiedi'),
      ),
      left.length > 0 && element('p', { class: 'proposals' }, ...left.map(([question]) => element('button', { type: 'button', class: 'link', onclick: () => ask(question) }, question))),
    );
  }

  // Capitolo ----------------------------------------------------------------------------------

  function checks(index, now) {
    const list = chapters[index].checks;
    return (
      list.length > 0 && [
        element('h2', {}, 'Lo puoi sapere solo tu'),
        ...list.map((text, place) => {
          const key = `${index}-${place}`;
          return element('label', { class: 'check' }, element('input', { type: 'checkbox', checked: now.checked.has(key), onchange: () => guide.check(key) }), text);
        }),
      ]
    );
  }

  function content(index, now) {
    const chapter = chapters[index];
    const others = chapter.count - chapter.files.length;
    return [
      element('div', { class: 'intro' }, element('h1', {}, chapter.title), ...chapter.text.map((text) => element('p', {}, text)), checks(index, now)),
      ...chapter.files.map((file) => fileOf(file, now)),
      others > 0 && element('p', { class: 'others hint' }, chapter.isSame ? `Altri ${others} file cambiano nello stesso modo.` : `Nel prototipo mancano gli altri ${others === 1 ? 'file' : `${others} file`} del capitolo.`),
      questions(index, now),
    ];
  }

  function goOn() {
    if (guide.seeAndGoOn() === false) {
      Prototype.askSend();
    }
  }

  let last = null;
  function draw(now) {
    const isShown = now.isShown && now.written > 0;
    section.hidden = isShown === false;
    if (isShown === false) {
      last = null;
      return;
    }
    const index = now.opened;
    const top = last === index ? section.querySelector('.chapter').scrollTop : 0;
    const missing = chapters.length - new Set(now.seen).add(index).size;
    const isReady = now.phase === 'ready';
    section.replaceChildren(
      element(
        'header',
        {},
        element('span', {}, `Capitolo ${index + 1}${isReady ? ` di ${chapters.length}` : ''}`),
        element('button', { type: 'button', class: 'tool', 'aria-label': 'Capitolo precedente', title: 'Capitolo precedente', disabled: index === 0, onclick: () => guide.open(index - 1) }, icon('up')),
        element('button', { type: 'button', class: 'tool', 'aria-label': 'Capitolo successivo', title: 'Capitolo successivo', disabled: index >= now.written - 1, onclick: () => guide.open(index + 1) }, icon('down')),
        element('button', { type: 'button', class: 'tool leave', onclick: guide.leave }, icon('close'), element('span', {}, 'Torna al grafo')),
      ),
      element('div', { class: 'chapter' }, ...content(index, now).flat().filter(Boolean)),
      element('div', { class: 'guide-foot' }, element('span', { class: 'hint' }, missing === 0 ? 'È l’ultimo che mancava' : `Ne ${missing === 1 ? 'resta 1' : `restano ${missing}`}`), button(missing === 0 ? 'Visto, prepara la revisione' : 'Visto, vai al prossimo', goOn, isReady ? 'strong' : '')),
    );
    section.querySelector('.chapter').scrollTop = top;
    last = index;
  }

  document.addEventListener('keydown', (event) => {
    if (guide.now().isShown && event.key === 'Enter' && event.ctrlKey && document.querySelector('dialog') === null) {
      event.preventDefault();
      event.stopPropagation();
      goOn();
    }
  }, true);

  Prototype.showRemark = (remark) => {
    guide.open(chapters.findIndex(({ files }) => files.some(({ path }) => path === remark.path)));
    section.querySelector(`[data-remark="${remark.id}"]`)?.scrollIntoView({ block: 'center' });
  };
  guide.whenItChanges(draw);
})();
