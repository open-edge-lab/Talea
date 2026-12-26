// Che cosa si può fare su un commit, un branch, un tag o uno stash.
'use strict';

(() => {
  const { element, ask, openMenu } = Prototype;
  const { state, operations, byId, headId, headName, nameOf, local } = Prototype.work;
  const change = (run) => () => Prototype.change(run);
  const short = (id) => id.slice(0, 7);

  const field = (label, attributes) => element('label', { class: 'field' }, label, element('input', { autocomplete: 'off', spellcheck: 'false', ...attributes }));
  const check = (label, name, checked) => element('label', { class: 'check' }, element('input', { type: 'checkbox', name, checked }), label);
  const INVALID_NAME = /[\s~^:?*[\\]|\.\.|^[-/]|[/.]$|\/\/|@\{/;

  const checkName = (name, taken) => {
    if (name === '') {
      return 'Scrivi un nome.';
    }
    if (INVALID_NAME.test(name)) {
      return 'Questo nome contiene caratteri che git non ammette, come spazi o due punti.';
    }
    return taken(name) ? `${name} esiste già.` : null;
  };
  const isBranch = (name) => local(name) !== undefined;
  const isTag = (name) => state.refs.some((ref) => ref.kind === 'tag' && ref.name === name);

  const askBranch = (id) =>
    ask({
      title: 'Nuovo branch',
      content: [element('p', { class: 'hint' }, `Parte da ${short(id)}, ${byId().get(id).subject}`), field('Nome', { name: 'name', placeholder: 'feature/nome' }), check('Passa subito al nuovo branch', 'switch', true)],
      yes: 'Crea il branch',
      onYes: (form) => {
        const name = form.get('name').trim().replace(/\s+/g, '-');
        return checkName(name, isBranch) ?? Prototype.change(() => operations.createBranch(name, id, form.get('switch') !== null));
      },
    });

  const askTag = (id) =>
    ask({
      title: 'Nuovo tag',
      content: [element('p', { class: 'hint' }, `Su ${short(id)}, ${byId().get(id).subject}`), field('Nome', { name: 'name', placeholder: 'v2.5.0' }), field('Messaggio, facoltativo', { name: 'message' })],
      yes: 'Crea il tag',
      onYes: (form) => {
        const name = form.get('name').trim();
        return checkName(name, isTag) ?? Prototype.change(() => operations.createTag(name, id));
      },
    });

  const askRename = (ref) =>
    ask({
      title: `Rinomina ${ref.name}`,
      content: [field('Nuovo nome', { name: 'name', value: ref.name })],
      yes: 'Rinomina',
      onYes: (form) => {
        const name = form.get('name').trim().replace(/\s+/g, '-');
        return checkName(name, isBranch) ?? Prototype.change(() => operations.renameBranch(ref, name));
      },
    });

  function askDeleteBranch(ref) {
    const known = byId();
    const others = Prototype.reachable(known, state.refs.filter((other) => other !== ref && other.kind !== 'stash').map(({ target }) => target));
    const lost = [...Prototype.reachable(known, [ref.target])].filter((id) => others.has(id) === false).length;
    if (lost === 0) {
      Prototype.change(() => operations.deleteReference(ref));
      return;
    }
    ask({
      title: `Eliminare ${ref.name}?`,
      content: [element('p', {}, `Contiene ${lost === 1 ? 'un commit che non è' : `${lost} commit che non sono`} in nessun altro branch.`), element('p', { class: 'hint' }, 'Finché Talea resta aperta puoi recuperarlo con Annulla.')],
      yes: 'Elimina il branch',
      no: 'Tienilo',
      isDangerous: true,
      onYes: () => Prototype.change(() => operations.deleteReference(ref)),
    });
  }

  const askHardReset = (id) =>
    ask({
      title: `Riportare ${headName()} a ${short(id)} e scartare tutto?`,
      content: [element('p', {}, 'Le modifiche locali e i commit successivi escono dal branch.'), element('p', { class: 'hint' }, 'Finché Talea resta aperta puoi recuperarli con Annulla.')],
      yes: 'Scarta tutto',
      no: 'Lascia com’è',
      isDangerous: true,
      onYes: () => Prototype.change(() => operations.reset(id, false)),
    });

  /** Se le modifiche locali toccano gli stessi file, git si rifiuta: si propone di metterle da parte. */
  function merge(ref) {
    const inTheWay = ref.name === 'main' ? state.files.filter(({ path }) => path === 'config/zones.yaml') : [];
    if (inTheWay.length === 0) {
      Prototype.change(() => operations.merge(ref));
      return;
    }
    ask({
      title: 'Le modifiche locali sono d’intralcio',
      content: [element('p', {}, 'L’unione cambia anche questi file:'), element('ul', { class: 'paths' }, ...inTheWay.map(({ path }) => element('li', { class: 'mono' }, path))), element('p', { class: 'hint' }, 'Talea può metterle da parte e rimetterle al loro posto alla fine. Se non si riuscisse, restano in uno stash.')],
      yes: 'Metti da parte e unisci',
      onYes: () => Prototype.change(() => operations.merge(ref, true)),
    });
  }

  const merging = (ref) => ({ label: `Unisci ${nameOf(ref)} in ${headName()}`, detail: 'merge', run: () => merge(ref) });
  const rebasing = (ref) => ({ label: `Fai partire ${headName()} da ${nameOf(ref)}`, detail: 'rebase', run: change(() => operations.rebase(ref)) });

  Prototype.menuOfBranch = (x, y, ref) => {
    const isCurrent = ref.kind === 'local' && ref.name === state.head;
    const isPaused = state.paused !== null;
    openMenu(
      x,
      y,
      nameOf(ref),
      [
        ...(isCurrent || isPaused ? [] : [{ label: ref.kind === 'remote' ? `Crea ${ref.name} in locale e passaci` : `Passa a ${ref.name}`, detail: 'switch', run: change(() => operations.switchTo(ref)) }, merging(ref), rebasing(ref), null]),
        { label: 'Crea un branch da qui…', run: () => askBranch(ref.target) },
        { label: 'Apri in un’altra cartella…', detail: 'worktree', run: () => Prototype.say('La scelta della cartella funziona nella versione vera') },
        ...(ref.kind === 'local' ? [null, { label: 'Rinomina…', run: () => askRename(ref) }] : []),
        ...(ref.kind === 'local' && isCurrent === false ? [{ label: 'Elimina…', tone: 'removed', run: () => askDeleteBranch(ref) }] : []),
      ],
    );
  };

  /** Lasciando un branch su un altro: le stesse voci del menu, fra quei due. */
  Prototype.menuOfDrop = (x, y, dragged, target) => {
    const isOntoCurrent = target.kind === 'local' && target.name === state.head;
    const isFromCurrent = dragged.kind === 'local' && dragged.name === state.head;
    if (isOntoCurrent) {
      openMenu(x, y, `${nameOf(dragged)} su ${nameOf(target)}`, [merging(dragged), rebasing(dragged)]);
    } else if (isFromCurrent) {
      openMenu(x, y, `${nameOf(dragged)} su ${nameOf(target)}`, [rebasing(target), merging(target)]);
    } else {
      Prototype.say('Trascina un branch da o verso quello su cui lavori');
    }
  };

  Prototype.menuOfCommit = (x, y, id) => {
    const commit = byId().get(id);
    const isHead = id === headId();
    openMenu(x, y, `${short(id)} ${commit.subject}`, [
      { label: 'Crea un branch da qui…', run: () => askBranch(id) },
      { label: 'Crea un tag…', run: () => askTag(id) },
      null,
      ...(isHead ? [] : [{ label: `Copia su ${headName()}`, detail: 'cherry-pick', run: change(() => operations.cherryPick(commit)) }]),
      { label: 'Crea il commit contrario', detail: 'revert', run: change(() => operations.revert(commit)) },
      ...(isHead ? [] : [{ label: 'Passa a questo commit, senza branch', detail: 'checkout', run: change(() => operations.detach(id)) }]),
      ...(isHead
        ? []
        : [
            null,
            { label: `Riporta ${headName()} qui, tieni le modifiche`, detail: 'reset', run: change(() => operations.reset(id, true)) },
            { label: `Riporta ${headName()} qui, scarta tutto…`, detail: 'reset hard', tone: 'removed', run: () => askHardReset(id) },
          ]),
    ]);
  };

  Prototype.menuOfStash = (x, y, ref) =>
    openMenu(x, y, ref.name, [
      { label: 'Riprendi le modifiche', detail: 'pop', run: change(() => operations.takeStash(ref)) },
      { label: 'Applica e tieni da parte', detail: 'apply', run: () => Prototype.say('Come Riprendi, ma lo stash resta nell’elenco') },
      null,
      { label: 'Elimina lo stash', tone: 'removed', run: change(() => operations.dropStash(ref)) },
    ]);

  Prototype.menuOfTag = (x, y, ref) =>
    openMenu(x, y, ref.name, [
      { label: 'Crea un branch da qui…', run: () => askBranch(ref.target) },
      null,
      { label: 'Elimina il tag', tone: 'removed', run: change(() => operations.deleteReference(ref)) },
    ]);

  Prototype.askBranch = askBranch;
})();
