// L'ultimo passo: chi rivede sceglie il parere, rilegge i commenti e li invia con il proprio nome.
'use strict';

(() => {
  const { element, ask, guide, guided } = Prototype;
  const { request } = guided;

  const VERDICTS = [
    ['approved', 'Approva', 'approvata'],
    ['commented', 'Commenta soltanto', 'commentata'],
    ['changes', 'Chiedi modifiche', 'rimandata a chi l’ha scritta'],
  ];

  Prototype.askSend = () => {
    const kept = guide.kept();
    const undecided = guide.undecided().length;
    const { ME } = Prototype;
    ask({
      title: `La tua revisione della ${Prototype.nameOfRequest(request).toLowerCase()}`,
      content: [
        undecided > 0 && element('p', { class: 'hint' }, undecided === 1 ? 'Un’osservazione aspetta ancora una tua scelta: non si invia.' : `${undecided} osservazioni aspettano ancora una tua scelta: non si inviano.`),
        element(
          'fieldset',
          { class: 'verdicts' },
          element('legend', { class: 'hint' }, 'Il parere è tuo: la guida non ne propone uno.'),
          ...VERDICTS.map(([value, label]) => element('label', { class: 'check' }, element('input', { type: 'radio', name: 'verdict', value }), label)),
        ),
        element('label', { class: 'field' }, 'Testo, se vuoi', element('textarea', { name: 'text', rows: 3 })),
        kept.length > 0 &&
          element(
            'ul',
            { class: 'to-send' },
            ...kept.map(({ id, path, line }) => element('li', {}, element('span', { class: 'mono' }, `${path}:${line}`), element('span', {}, guide.now().comments.get(id)))),
          ),
        element('label', { class: 'check' }, element('input', { type: 'checkbox', name: 'tell' }), 'Scrivi che ti ha aiutato un LLM'),
      ].filter(Boolean),
      yes: `Invia su ${Prototype.service().name}`,
      no: 'Non ora',
      onYes: (form) => {
        const verdict = form.get('verdict');
        const text = form.get('text').trim();
        if (verdict === null) {
          return 'Scegli il parere.';
        }
        if (verdict !== 'approved' && text === '' && kept.length === 0) {
          return 'Scrivi un testo, o tieni almeno un’osservazione.';
        }
        const [, , said] = VERDICTS.find(([value]) => value === verdict);
        const mine = { author: ME, opinion: verdict, text: text === '' ? undefined : text };
        Prototype.requests = Prototype.requests.map((other) => (other.number === request.number ? { ...other, reviews: [mine], comments: other.comments + kept.length } : other));
        guide.leave();
        Prototype.say(`${Prototype.nameOfRequest(request)} ${said}${kept.length === 0 ? '' : `, con ${kept.length === 1 ? '1 commento' : `${kept.length} commenti`} sulle righe`}`);
        return undefined;
      },
    });
  };

  // Il selettore in basso serve solo al prototipo -----------------------------------------------

  const select = document.querySelector('#meanwhile');
  const OPTIONS = [
    ['', 'niente'],
    ['commits', 'arrivano altri commit'],
    ['failure', 'l’LLM smette di rispondere'],
  ];
  select.append(...OPTIONS.map(([value, label]) => element('option', { value }, label)));
  select.addEventListener('change', () => {
    guide.fail(select.value === 'failure');
    if (select.value === 'commits') {
      if (guide.now().phase === 'ready') {
        guide.arrive();
      } else {
        Prototype.say('Prima fai scrivere la guida, poi scegli che arrivano altri commit');
        select.value = '';
      }
    }
    if (select.value === 'failure' && guide.now().phase === 'ready') {
      Prototype.say('Si vede facendo scrivere la guida da capo');
    }
  });
  guide.whenItChanges(() => Prototype.redrawRequests());
})();
