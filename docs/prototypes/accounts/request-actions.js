// Ciò che si fa con una richiesta: aprirla, crearla, approvarla e unirla.
'use strict';

(() => {
  const { element, ask, field, say } = Prototype;
  const { state, operations, byId, add } = Prototype.work;

  const remote = (name) => state.refs.find((ref) => ref.kind === 'remote' && ref.name === name);
  const redraw = () => operations.stage('', new Set());
  const upperFirst = (text) => text[0].toUpperCase() + text.slice(1);
  Prototype.nameOfRequest = ({ number }) => `${upperFirst(Prototype.service().one)} ${Prototype.service().sign}${number}`;

  const area = (label, attributes, text = '') => element('label', { class: 'field' }, label, element('textarea', { rows: 5, ...attributes }, text));
  const choice = (label, name, options) =>
    element('label', { class: 'field' }, label, element('select', { name }, ...options.map(([value, text]) => element('option', { value }, text))));

  // Unire -------------------------------------------------------------------------------------

  /** Ogni modo dice che cosa resterà nella storia: è l'unica differenza che conta. */
  const METHODS = [
    ['merge', 'Con un commit di unione: restano tutti i commit'],
    ['squash', 'In un solo commit, con il titolo della richiesta'],
    ['rebase', 'I commit uno dopo l’altro, senza unione'],
  ];

  function merge(request, { method, isDeleting }) {
    const source = remote(request.branch);
    const target = remote(request.into);
    const { one, sign } = Prototype.service();
    const subject = method === 'merge' ? `Merge ${one} ${sign}${request.number} from ${request.branch}` : `${request.title} (${sign}${request.number})`;
    const parents = method === 'merge' ? [target.target, source.target] : [target.target];
    const { id } = add({ parents, subject, author: Prototype.ME });
    state.refs = state.refs.map((ref) => (ref === target ? { ...ref, target: id } : ref)).filter((ref) => isDeleting === false || ref !== source);
    Prototype.requests = Prototype.requests.filter((other) => other !== request);
    redraw();
    say(`${Prototype.nameOfRequest(request)} unita in ${request.into}. Per averla qui, passa a ${request.into} e fai Pull`);
  }

  Prototype.askMerge = (request, onDone) => {
    const isMine = state.head === request.branch;
    ask({
      title: `Unire ${request.branch} in ${request.into}?`,
      content: [
        choice('Come', 'method', METHODS),
        element('label', { class: 'check' }, element('input', { type: 'checkbox', name: 'delete', checked: isMine === false, disabled: isMine }), isMine ? `Il branch remoto resta: ci stai lavorando` : `Poi elimina ${request.branch} dal remoto`),
        element('p', { class: 'hint' }, `L’unione avviene su ${Prototype.service().name} e vale per tutti: da qui non si può annullare. I tuoi file e i tuoi branch locali non cambiano.`),
      ],
      yes: 'Unisci',
      no: 'Non ora',
      onYes: (form) => {
        merge(request, { method: form.get('method'), isDeleting: form.get('delete') !== null });
        onDone();
      },
    });
  };

  // Rivedere ----------------------------------------------------------------------------------

  const review = (request, opinion, text) => {
    const others = request.reviews.filter(({ author }) => author !== Prototype.ME);
    Prototype.requests = Prototype.requests.map((other) => (other === request ? { ...request, reviews: [...others, { author: Prototype.ME, opinion, text }] } : other));
  };

  Prototype.approve = (request, onDone) => {
    review(request, 'approved');
    onDone();
    say(`${Prototype.nameOfRequest(request)} approvata`);
  };

  Prototype.askChanges = (request, onDone) =>
    ask({
      title: 'Che cosa va cambiato?',
      content: [area('Commento', { name: 'text', required: true }), element('p', { class: 'hint' }, `Lo legge chiunque può vedere la ${Prototype.service().one}. I commenti alle singole righe si scrivono ancora su ${Prototype.service().name}.`)],
      yes: 'Chiedi modifiche',
      no: 'Non ora',
      onYes: (form) => {
        const text = form.get('text').trim();
        if (text === '') {
          return 'Scrivi che cosa va cambiato.';
        }
        review(request, 'changes', text);
        onDone();
        return undefined;
      },
    });

  // Creare ------------------------------------------------------------------------------------

  /** Titolo e testo vengono dai commit: quasi sempre bastano così. */
  function proposal() {
    const known = byId();
    const theirs = Prototype.reachable(known, [remote('main').target]);
    const mine = [];
    for (let id = Prototype.work.headId(); id !== undefined && theirs.has(id) === false; [id] = known.get(id).parents) {
      mine.push(known.get(id));
    }
    const [last] = mine;
    return { title: last?.subject ?? '', body: mine.length === 1 ? last.body : mine.map(({ subject }) => `- ${subject}`).join('\n'), count: mine.length };
  }

  Prototype.askNewRequest = (onDone) => {
    const { one, name } = Prototype.service();
    const branch = state.head;
    if (branch === null || branch === 'main') {
      say(branch === null ? 'Sei su un commit senza branch: creane uno per proporlo' : 'Sei su main: passa al branch che vuoi proporre');
      return;
    }
    const already = Prototype.requests.find((request) => request.branch === branch);
    if (already !== undefined) {
      onDone(already);
      return;
    }
    const { title, body, count } = proposal();
    const people = ['Marco Testa', 'Sara Conti', 'Luca Moretti', 'Elena Riva'];
    ask({
      title: `Nuova ${one}`,
      content: [
        element('p', { class: 'hint' }, `Da ${branch}, ${count} commit. ${Prototype.upstream() === undefined ? 'Il branch non è ancora nel remoto: lo pubblico io.' : 'Prima invio i commit che mancano.'}`),
        choice('Verso', 'into', [['main', 'main'], ['release/2.4', 'release/2.4']]),
        field('Titolo', { name: 'title', value: title }),
        area('Descrizione', { name: 'body' }, body),
        element(
          'fieldset',
          { class: 'people' },
          element('legend', {}, 'Chiedi una revisione a'),
          ...people.map((person) => element('label', { class: 'person' }, element('input', { type: 'checkbox', name: 'reviewer', value: person }), Prototype.pictureOf(person, 'small'), person)),
        ),
        element('label', { class: 'check' }, element('input', { type: 'checkbox', name: 'draft' }), 'È una bozza: non è ancora pronta da rivedere'),
      ],
      yes: 'Crea',
      no: 'Non ora',
      onYes: (form) => {
        if (form.get('title').trim() === '') {
          return 'Scrivi un titolo.';
        }
        Prototype.runSteps('push', [{ text: 'Invio', until: 100, isNetwork: true }], () => {
          const target = Prototype.work.headId();
          const isKnown = remote(branch) !== undefined;
          state.refs = isKnown ? state.refs.map((ref) => (ref === remote(branch) ? { ...ref, target } : ref)) : [...state.refs, { kind: 'remote', remote: 'origin', name: branch, target }];
          state.refs = state.refs.map((ref) => (ref.kind === 'local' && ref.name === branch ? { ...ref, upstream: branch } : ref));
          const request = {
            number: 219,
            title: form.get('title').trim(),
            author: Prototype.ME,
            branch,
            into: form.get('into'),
            time: Date.now(),
            isDraft: form.get('draft') !== null,
            body: form.get('body').trim(),
            checks: ['build', 'test (linux)', 'test (windows)', 'lint'].map((check) => ({ name: check, result: 'running' })),
            reviews: form.getAll('reviewer').map((author) => ({ author, opinion: 'asked' })),
            comments: 0,
          };
          Prototype.requests = [request, ...Prototype.requests];
          redraw();
          onDone(request);
          say(`${Prototype.nameOfRequest(request)} creata su ${name}`);
        });
        return undefined;
      },
    });
  };
})();
