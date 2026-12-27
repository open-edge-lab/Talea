// Le domande che nascono lavorando con un remoto. Compaiono solo quando serve una scelta.
'use strict';

(() => {
  const { element, ask } = Prototype;
  const { state, byId } = Prototype.work;

  const field = (label, attributes) => element('label', { class: 'field' }, label, element('input', { autocomplete: 'off', spellcheck: 'false', ...attributes }));
  const paragraph = (text) => element('p', {}, text);
  const hint = (text) => element('p', { class: 'hint' }, text);
  Prototype.field = field;

  const commitList = (ids) =>
    element(
      'ul',
      { class: 'commits' },
      ...ids.map((id) => {
        const { author, subject } = byId().get(id);
        return element('li', {}, element('span', {}, subject), element('span', { class: 'hint' }, author));
      }),
    );
  Prototype.commitList = commitList;

  /** Git chiede le credenziali solo se il portachiavi del PC non le conosce. */
  Prototype.askCredentials = (onYes) =>
    ask({
      title: 'gitlab.example.com ti chiede di farti riconoscere',
      content: [
        field('Nome utente', { name: 'user', value: 'giulia.ferri' }),
        field('Password o token personale', { name: 'password', type: 'password' }),
        element('label', { class: 'check' }, element('input', { type: 'checkbox', name: 'keep', checked: true }), 'Ricorda nel portachiavi del PC'),
        hint('Talea la passa a git e la dimentica: non finisce mai nel log, nell’indirizzo o su disco.'),
      ],
      yes: 'Accedi',
      no: 'Non ora',
      onYes,
    });

  Prototype.askPublish = (branch, onYes) =>
    ask({
      title: `Pubblica ${branch}`,
      content: [paragraph('È la prima volta che lo invii. Da qui in poi Pull e Push useranno quel branch remoto.'), field('Remoto', { name: 'remote', value: 'origin', readonly: true }), field('Nome nel remoto', { name: 'name', value: branch })],
      yes: 'Pubblica',
      onYes: (form) => (form.get('name').trim() === '' ? 'Scrivi un nome.' : onYes(form.get('name').trim())),
    });

  /** Il remoto ha dei commit che qui mancano: inviando si perderebbero, e git rifiuta. */
  Prototype.askPullFirst = (arrived, onYes) =>
    ask({
      title: arrived.length === 1 ? 'Nel remoto c’è un commit che non hai' : `Nel remoto ci sono ${arrived.length} commit che non hai`,
      content: [commitList(arrived), hint('Non è stato inviato nulla. Prima vanno uniti ai tuoi.')],
      yes: 'Pull, poi Push',
      no: 'Non ora',
      onYes,
    });

  Prototype.askRewritten = (lost, { onRebase, onMerge }) =>
    ask({
      title: 'La storia del branch remoto è stata riscritta',
      content: [
        paragraph(lost.length === 1 ? 'Questo commit, che avevi già ricevuto, nel remoto non c’è più:' : 'Questi commit, che avevi già ricevuto, nel remoto non ci sono più:'),
        commitList(lost),
        hint('Mettendo i tuoi commit dopo quelli nuovi, quello tolto non ritorna. Unendo, invece, tornerebbe.'),
        element('button', { type: 'button', class: 'link', onclick: (event) => (event.target.closest('dialog').close(), onMerge()) }, 'Unisci comunque'),
      ],
      yes: 'Metti i miei dopo i nuovi',
      no: 'Non ora',
      onYes: onRebase,
    });

  Prototype.askOverwrite = (branch, lost, onYes) =>
    ask({
      title: `Sovrascrivere origin/${branch}?`,
      content: [
        paragraph(lost.length === 0 ? 'Il branch remoto diventerà uguale al tuo.' : 'Il branch remoto diventerà uguale al tuo e perderà questi commit:'),
        lost.length > 0 && commitList(lost),
        hint('Se nel frattempo qualcuno ha inviato altro, Talea si ferma. Questa scelta non si può annullare: avvisa chi lavora sullo stesso branch.'),
      ].filter(Boolean),
      yes: 'Sovrascrivi il remoto',
      no: 'Lascia com’è',
      isDangerous: true,
      onYes,
    });

  Prototype.sayFailure = (text, onRetry) => {
    const toast = document.querySelector('.toast');
    Prototype.say(text);
    toast.append(element('button', { type: 'button', onclick: () => ((toast.hidden = true), onRetry()) }, 'Riprova'));
  };

  /** Dove sta il branch remoto seguito da quello su cui si lavora, se ce n'è uno. */
  Prototype.upstream = () => {
    const branch = state.refs.find(({ kind, name }) => kind === 'local' && name === state.head);
    return state.refs.find(({ kind, name }) => kind === 'remote' && branch !== undefined && name === branch.upstream);
  };
})();
