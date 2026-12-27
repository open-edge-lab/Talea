// Pannello delle modifiche locali: che cosa entra nel prossimo commit, e il commit stesso.
'use strict';

(() => {
  const { element, icon, ask } = Prototype;
  const { state, operations, headName } = Prototype.work;

  const count = (number, one, many) => `${number} ${number === 1 ? one : many}`;
  const action = (name, title, run) => element('button', { type: 'button', class: 'row-action', title, 'aria-label': title, onclick: run }, icon(name));

  const path = (full) => {
    const slash = full.lastIndexOf('/') + 1;
    return element('span', { class: 'path' }, element('span', { class: 'folder' }, full.slice(0, slash)), full.slice(slash));
  };

  Prototype.askDiscard = (file, indexes, what) =>
    ask({
      title: indexes === null ? `Scartare le modifiche a ${file.path.split('/').at(-1)}?` : `Scartare ${what}?`,
      content: [element('p', {}, file.isNew ? 'Il file non è mai stato salvato in un commit: finirà nel cestino.' : 'Torna com’era nell’ultima versione in stage.'), element('p', { class: 'hint' }, 'Finché Talea resta aperta puoi recuperarle con Annulla.')],
      yes: 'Scarta',
      no: 'Tienile',
      isDangerous: true,
      onYes: () => Prototype.change(() => operations.discard(file.path, new Set(indexes ?? Prototype.changesOf(file, 'unstaged')), indexes === null ? 'Modifiche' : what)),
    });

  function fileRow({ file, path: name, added, removed }, side, actions) {
    const [mark, tone, title] = file.isNew ? (side === 'staged' ? ['A', 'added', 'Aggiunto'] : ['?', 'added', 'Non tracciato']) : ['M', 'changed', 'Modificato'];
    const isOpen = actions.openFile?.path === name && actions.openFile.side === side;
    return element(
      'div',
      { class: 'change', 'aria-current': String(isOpen) },
      element('button', { type: 'button', class: 'file', 'data-path': name, title: `${title}: ${name}`, onclick: () => actions.open(name, side) }, element('span', { class: `state ${tone}` }, mark), path(name)),
      element('span', { class: 'counts' }, element('span', { class: 'added mono' }, `+${added}`), removed > 0 && element('span', { class: 'removed mono' }, `−${removed}`)),
      element(
        'span',
        { class: 'row-actions' },
        side === 'unstaged' && action('discard', 'Scarta le modifiche', () => Prototype.askDiscard(file, null)),
        side === 'unstaged' ? action('plus', 'Metti in stage', () => Prototype.change(() => operations.stage(name))) : action('minus', 'Togli dallo stage', () => Prototype.change(() => operations.unstage(name))),
      ),
    );
  }

  const group = (title, files, side, actions, ...commands) => [
    element('h2', { class: 'files-heading' }, title, element('span', { class: 'distance' }, files.length), element('span', { class: 'total' }, ...commands)),
    ...files.map((file) => fileRow(file, side, actions)),
    files.length === 0 && element('p', { class: 'nothing' }, side === 'staged' ? 'Niente in stage: il commit prenderebbe tutto.' : 'Tutto è in stage.'),
  ];
  const command = (label, run) => element('button', { type: 'button', class: 'link', onclick: run }, label);

  const askDiscardAll = (files) =>
    ask({
      title: 'Scartare tutte le modifiche locali?',
      content: [element('p', {}, `${count(files, 'file torna', 'file tornano')} com’era nell’ultimo commit, anche se in stage. Quelli mai salvati in un commit finiscono nel cestino.`), element('p', { class: 'hint' }, 'Finché Talea resta aperta puoi recuperarle con Annulla.')],
      yes: 'Scarta tutto',
      no: 'Tienile',
      isDangerous: true,
      onYes: () => Prototype.change(() => operations.discardAll()),
    });

  function commitBox(staged, unstaged) {
    const { draft } = state;
    const isAll = staged === 0 && draft.isAmending === false;
    const files = isAll ? unstaged : staged;
    const label = draft.isAmending ? 'Modifica l’ultimo commit' : isAll ? 'Commit di tutto' : `Commit di ${count(files, 'file', 'file')}`;
    const subject = element('input', { id: 'subject', name: 'subject', value: draft.subject, placeholder: 'Che cosa cambia', 'aria-label': 'Titolo del commit', autocomplete: 'off' });
    const body = element('textarea', { name: 'body', rows: '3', placeholder: 'Perché, se serve', 'aria-label': 'Descrizione del commit' }, draft.body);
    const length = element('span', { class: 'length' });
    const submit = element('button', { type: 'submit', class: 'button commit' }, element('span', {}, label), element('span', { class: 'commit-place' }, icon('branch'), headName()));
    const follow = () => {
      Object.assign(draft, { subject: subject.value, body: body.value });
      const letters = subject.value.length;
      length.textContent = letters > 50 ? `${letters} / 72` : '';
      length.classList.toggle('changed', letters > 72);
      submit.disabled = subject.value.trim() === '' || (files === 0 && draft.isAmending === false);
    };
    const form = element(
      'form',
      {
        class: 'commit-box',
        oninput: follow,
        onsubmit: (event) => {
          event.preventDefault();
          Prototype.change(() => Prototype.runHooks(submit, () => (isAll && operations.stage(), operations.commit())));
        },
        onkeydown: (event) => event.key === 'Enter' && (event.ctrlKey || event.metaKey) && submit.disabled === false && form.requestSubmit(),
      },
      element('div', { class: 'subject-line' }, subject, length),
      body,
      element(
        'label',
        { class: 'check' },
        element('input', {
          type: 'checkbox',
          checked: draft.isAmending,
          onchange: (event) => {
            const last = Prototype.work.byId().get(Prototype.work.headId());
            state.draft = event.target.checked ? { subject: last.subject, body: last.body, isAmending: true } : { subject: '', body: '', isAmending: false };
            Prototype.refreshPanel();
          },
        }),
        'Modifica l’ultimo commit',
      ),
      submit,
    );
    follow();
    return form;
  }

  function conflictRow(conflict, actions) {
    const { path: name, about, choice } = conflict;
    const { from, into, sides = { ours: into.split('/').at(-1), theirs: from } } = state.paused;
    const pick = (value, label) => element('button', { type: 'button', 'aria-pressed': String(choice === value), onclick: () => operations.resolve(name, choice === value ? null : value) }, label);
    return element(
      'div',
      { class: 'conflict', 'data-resolved': String(choice !== null) },
      element('button', { type: 'button', class: 'file', 'data-path': name, title: `In conflitto: ${name}`, onclick: () => actions.open(name, 'unstaged') }, element('span', { class: `state ${choice === null ? 'removed' : 'added'}` }, icon(choice === null ? 'warning' : 'check')), path(name)),
      element('p', { class: 'hint' }, choice === null ? about : choice === 'edited' ? 'risolto nell’editor' : `hai tenuto: ${sides[choice]}`),
      element('div', { class: 'versions' }, element('span', {}, 'Tieni'), element('span', { class: 'choice' }, pick('ours', sides.ours), pick('theirs', sides.theirs), pick('edited', 'Nell’editor…'))),
    );
  }

  function pausedView(actions) {
    const { conflicts, from, into } = state.paused;
    const { heading = `${from} in ${into}`, hint = 'Le parti senza conflitti sono già a posto.' } = state.paused;
    const left = conflicts.filter(({ choice }) => choice === null).length;
    return [
      element('h1', {}, heading),
      element('p', { class: 'hint inset' }, `Scegli una versione per ogni file, oppure modificalo nel tuo editor. ${hint}`),
      element('h2', { class: 'files-heading' }, 'In conflitto', element('span', { class: 'distance' }, left === 0 ? 'risolti' : `${left} da risolvere`)),
      ...conflicts.map((conflict) => conflictRow(conflict, actions)),
    ];
  }

  Prototype.showLocalChanges = (panel, actions) => {
    const staged = Prototype.filesOn(state.files, 'staged');
    const unstaged = Prototype.filesOn(state.files, 'unstaged');
    const scroll = panel.querySelector('.changes-list')?.scrollTop ?? 0;
    const list =
      state.paused !== null
        ? pausedView(actions)
        : [
            element('h1', {}, 'Modifiche locali'),
            state.files.length === 0 && element('p', { class: 'nothing' }, 'Nessun file cambiato dopo l’ultimo commit.'),
            ...(state.files.length === 0
              ? []
              : [
                  ...group('Non in stage', unstaged, 'unstaged', actions, unstaged.length > 0 && command('Scarta tutto', () => askDiscardAll(state.files.length)), unstaged.length > 0 && command('Tutto in stage', () => Prototype.change(() => operations.stage()))),
                  ...group('In stage', staged, 'staged', actions, staged.length > 0 && command('Togli tutto', () => Prototype.change(() => operations.unstage()))),
                ]),
          ];
    panel.replaceChildren(element('div', { class: 'local-changes' }, element('div', { class: 'changes-list' }, ...list.filter(Boolean)), state.paused === null && commitBox(staged.length, unstaged.length)));
    panel.querySelector('.changes-list').scrollTop = scroll;
  };
})();
