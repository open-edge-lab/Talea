// Unisce i pezzi: grafo, pannelli, menu, trascinamento e tastiera. Viene da `local-changes/app.js`.
'use strict';

(() => {
  const { element, icon, keyOf, ask } = Prototype;
  const { state, operations, byId, headId, headName, lastLabel, follow } = Prototype.work;
  const find = (selector) => document.querySelector(selector);
  const CHANGES = 'changes';

  const view = { selected: CHANGES, openFile: null, isSideBySide: false, isolated: null, hidden: new Set() };
  /** Il pannello dei riferimenti legge sempre questi due: si aggiornano sul posto. */
  const shownReferences = [];
  const distances = new Map();
  let model = null;
  let isTrusted = false;

  const isBranch = ({ kind }) => kind === 'local' || kind === 'remote';

  function measureDistances(known) {
    distances.clear();
    for (const branch of state.refs.filter(({ kind }) => kind === 'local')) {
      const upstream = state.refs.find(({ kind, name }) => kind === 'remote' && name === branch.upstream);
      if (upstream !== undefined) {
        const { ahead, behind } = Prototype.distanceOf(known, branch, upstream);
        distances.set(keyOf(branch), [ahead > 0 && `↑${ahead}`, behind > 0 && `↓${behind}`].filter(Boolean).join(' '));
      }
    }
  }

  function labelsFor(branches) {
    const labels = new Map();
    for (const reference of [...branches, ...shownReferences.filter(({ kind }) => kind === 'tag')]) {
      const list = labels.get(reference.target) ?? [];
      const twin = list.find(({ kind, name }) => kind === 'local' && reference.kind === 'remote' && name === reference.name);
      if (twin !== undefined) {
        twin.isAlsoRemote = true;
      } else {
        list.push({ ...reference });
      }
      labels.set(reference.target, list.sort((one, other) => Number(other.isCurrent ?? false) - Number(one.isCurrent ?? false)));
    }
    return labels;
  }

  function changesRow() {
    if (state.paused !== null) {
      const left = state.paused.conflicts.filter(({ choice }) => choice === null).length;
      const progress = left === 0 ? 'pronta da completare' : left === 1 ? '1 conflitto da risolvere' : `${left} conflitti da risolvere`;
      if (state.paused.isAboutWork === true) {
        return { id: CHANGES, parents: [headId()], kind: 'changes', subject: `Modifiche locali: ${left === 0 ? 'conflitti risolti' : progress}`, author: '' };
      }
      return { id: CHANGES, parents: [headId(), state.paused.target], kind: 'changes', subject: `Unione di ${state.paused.from} in pausa: ${progress}`, author: '' };
    }
    const count = state.files.length;
    return { id: CHANGES, parents: [headId()], kind: 'changes', subject: count === 0 ? 'Nessuna modifica locale' : `Modifiche locali: ${count} file`, author: '' };
  }

  const graph = Prototype.createGraph({ viewport: find('.history'), onSelect: (id) => select(id), onDraw: () => {} });

  function refresh() {
    const known = byId();
    measureDistances(known);
    shownReferences.splice(0, shownReferences.length, ...state.refs.map((ref) => ({ ...ref, isCurrent: ref.kind === 'local' && ref.name === state.head })));
    const branches = shownReferences.filter(isBranch);
    const isolated = branches.find((branch) => keyOf(branch) === view.isolated);
    const visible = isolated !== undefined ? [isolated] : branches.filter((branch) => view.hidden.has(keyOf(branch)) === false);
    let { commits } = state;
    if (isolated !== undefined || view.hidden.size > 0) {
      const kept = Prototype.reachable(known, [headId(), ...visible.map(({ target }) => target)]);
      commits = commits.filter(({ id }) => kept.has(id));
    }
    commits = [changesRow(), ...commits];
    const trunk = Prototype.trunkOf(known, headId());
    trunk.add(CHANGES);
    if (view.selected !== CHANGES && known.has(view.selected) === false) {
      view.selected = headId();
    }
    model = { commits, arrangement: Prototype.arrange(commits, trunk), labels: labelsFor(visible), matches: null, words: [], head: headId(), selected: view.selected };
    const { scrollTop } = find('.history');
    graph.show(model);
    find('.history').scrollTop = scrollTop;
    references.update(view, new Map(commits.map(({ id }, index) => [id, model.arrangement.nodes[index].color])));
    find('#head-name').textContent = headName();
    find('#head-distance').textContent = distances.get(`local:${state.head}`) ?? '';
    const last = lastLabel();
    find('#undo').disabled = last === null || state.paused !== null;
    find('#undo').title = state.paused !== null ? 'Prima completa o abbandona l’unione' : last === null ? 'Niente da annullare' : `Annulla: ${last}`;
    Prototype.showCounts();
    showPaused();
    refreshPanel();
    if (view.openFile !== null) {
      drawFile();
    }
  }

  function showPaused() {
    const bar = find('.paused');
    bar.hidden = state.paused === null;
    if (state.paused === null) {
      return;
    }
    const { conflicts } = state.paused;
    const left = conflicts.filter(({ choice }) => choice === null).length;
    if (state.paused.isAboutWork === true) {
      bar.replaceChildren(
        icon('warning'),
        element('span', {}, element('strong', {}, 'Pull riuscito. '), left === 0 ? 'Hai scelto come unire le tue modifiche.' : 'Un file che stavi modificando è cambiato anche nel remoto, nelle stesse righe.'),
        element('span', { class: 'spacer' }),
        element('button', { type: 'button', class: 'button small', onclick: Prototype.undoPull }, 'Annulla il pull'),
        element('button', { type: 'button', class: 'button small strong', disabled: left > 0, onclick: Prototype.finishWork }, 'Fatto'),
      );
      return;
    }
    bar.replaceChildren(
      icon('warning'),
      element('span', {}, element('strong', {}, 'Unione in pausa. '), left === 0 ? 'I conflitti sono risolti.' : left === 1 ? 'Resta un file in conflitto.' : `Restano ${left} file in conflitto.`, state.paused.parked === null ? '' : ' Le modifiche che non avevi salvato aspettano da parte.'),
      element('span', { class: 'spacer' }),
      element('button', { type: 'button', class: 'button small', onclick: () => (closeFile(), operations.abandonMerge()) }, 'Abbandona l’unione'),
      element('button', { type: 'button', class: 'button small strong', disabled: left > 0, onclick: () => (closeFile(), operations.finishMerge()) }, 'Completa l’unione'),
    );
  }

  function refreshPanel() {
    const panel = find('.details');
    panel.classList.toggle('is-changes', view.selected === CHANGES);
    if (view.selected === CHANGES) {
      Prototype.showLocalChanges(panel, { open: openLocal, openFile: view.openFile });
      return;
    }
    const commit = byId().get(view.selected);
    Prototype.showCommit(panel, commit, { onOpen: openCommitted, onGoTo: select, onCopy: () => Prototype.say('SHA copiato') });
    const button = element('button', { type: 'button', class: 'button small actions', onclick: () => menuAt(button, (x, y) => Prototype.menuOfCommit(x, y, commit.id)) }, 'Azioni sul commit', icon('down', 'small'));
    panel.querySelector('h1').after(element('div', {}, button));
  }
  const menuAt = (node, open) => {
    const { left, bottom } = node.getBoundingClientRect();
    open(left, bottom + 4);
  };

  function select(id) {
    closeFile();
    view.selected = id;
    refresh();
    graph.reveal(model.commits.findIndex((commit) => commit.id === id));
  }

  // File aperti -----------------------------------------------------------------------------

  function openLocal(path, side) {
    if (state.paused !== null) {
      Prototype.say('In un conflitto vedi il file con i segni di git, come già ora');
      return;
    }
    Prototype.forgetChosen();
    view.openFile = { path, side };
    drawFile();
    refreshPanel();
    find('.difference').focus();
  }

  function openCommitted(path) {
    view.openFile = { path, side: null };
    drawFile();
    find('.difference').focus();
  }

  function drawFile() {
    const panel = find('.difference');
    find('.history').hidden = true;
    panel.hidden = false;
    if (view.openFile.side !== null) {
      Prototype.showLocalDifference(panel, view.openFile, { onClose: closeFile });
      return;
    }
    Prototype.showDifference(panel, view.openFile.path, {
      isSideBySide: view.isSideBySide,
      onChangeView: (isSideBySide) => {
        view.isSideBySide = isSideBySide;
        drawFile();
      },
      onClose: closeFile,
    });
  }

  function closeFile() {
    if (view.openFile !== null) {
      view.openFile = null;
      find('.difference').hidden = true;
      find('.history').hidden = false;
      refresh();
    }
  }

  // Modifiche -------------------------------------------------------------------------------

  /** La prima modifica chiede fiducia, se il repository porta con sé dei programmi. */
  Prototype.change = (run) => {
    if (isTrusted) {
      run();
      return;
    }
    const program = (when, command) => element('li', {}, element('span', {}, when), element('code', { class: 'mono' }, command));
    ask({
      title: 'Questo repository avvia dei suoi programmi',
      content: [
        element('p', {}, 'Finora Talea lo ha solo letto. Modificandolo, git avvierà anche questi:'),
        element('ul', { class: 'programs' }, program('Prima di ogni commit', '.husky/pre-commit'), program('Dopo aver scritto il messaggio', '.husky/commit-msg')),
        element('p', { class: 'hint' }, 'Te lo chiedo una volta sola, e di nuovo se i programmi cambiano. Un repository senza programmi suoi non chiede nulla.'),
      ],
      yes: 'Mi fido, procedi',
      no: 'Non modificare',
      onYes: () => {
        isTrusted = true;
        run();
      },
    });
  };

  /** Un hook può durare: si vede che sta lavorando e lo si può fermare. */
  Prototype.runHooks = (button, run) => {
    const waiting = element('div', { class: 'hook', role: 'status' }, element('span', {}, 'Gli hook stanno lavorando…'), element('button', { type: 'button', class: 'button small', onclick: () => (clearTimeout(timer), waiting.replaceWith(button), Prototype.say('Commit interrotto: non è cambiato nulla')) }, 'Interrompi'));
    const timer = setTimeout(run, 1100);
    button.replaceWith(waiting);
  };

  Prototype.refreshPanel = refreshPanel;
  follow(({ message, canUndo }) => {
    if (state.paused !== null) {
      view.selected = CHANGES;
    }
    refresh();
    if (typeof message === 'string') {
      Prototype.say(message, canUndo ? operations.undo : undefined);
    }
  });

  // Mouse e tastiera ------------------------------------------------------------------------

  const references = Prototype.createReferences({
    panel: find('.references'),
    references: shownReferences,
    distances,
    actions: {
      goTo: select,
      isolate: (key) => ((view.isolated = view.isolated === key ? null : key), refresh()),
      hide: (key) => {
        view.hidden = new Set(view.hidden);
        if (view.hidden.delete(key) === false) {
          view.hidden.add(key);
        }
        refresh();
      },
    },
  });

  /** Riferimento sotto il puntatore, nel grafo o nel pannello. */
  function referenceAt(target) {
    const label = target.closest('.rows .label');
    if (label !== null) {
      const kind = ['local', 'remote', 'tag'].find((name) => label.classList.contains(name));
      return state.refs.find((ref) => ref.kind === kind && ref.name === label.title);
    }
    const row = target.closest('.reference');
    const kind = row?.closest('[data-kind]').dataset.kind;
    return state.refs.find((ref) => ref.kind === kind && ref.name === row.querySelector('.open').title);
  }

  /** Commit a una certa altezza: la riga può essere in corso di disegno, quindi non si cerca nel DOM. */
  const commitAt = (event) => {
    const rows = event.target.closest('.history')?.querySelector('.rows');
    return rows && model.commits[Math.floor((event.clientY - rows.getBoundingClientRect().top) / 28)];
  };

  document.addEventListener('contextmenu', (event) => {
    const reference = referenceAt(event.target);
    const commit = commitAt(event);
    const { clientX: x, clientY: y } = event;
    if (reference === undefined && commit === undefined) {
      return;
    }
    event.preventDefault();
    if (reference !== undefined) {
      const menus = { local: Prototype.menuOfBranch, remote: Prototype.menuOfBranch, stash: Prototype.menuOfStash, tag: Prototype.menuOfTag };
      menus[reference.kind]?.(x, y, reference);
      return;
    }
    if (commit.kind === 'commit') {
      Prototype.menuOfCommit(x, y, commit.id);
    }
  });
  document.addEventListener('dblclick', (event) => {
    const reference = referenceAt(event.target);
    if (reference !== undefined && isBranch(reference) && reference.name !== state.head && state.paused === null) {
      Prototype.change(() => operations.switchTo(reference));
    }
  });

  let dragged;
  document.addEventListener('pointerover', (event) => {
    const node = event.target.closest('.rows .label.local, .rows .label.remote, .reference');
    if (node !== null) {
      node.draggable = isBranch(referenceAt(node) ?? { kind: '' });
    }
  });
  document.addEventListener('dragstart', (event) => (dragged = referenceAt(event.target)));
  document.addEventListener('dragover', (event) => {
    const target = referenceAt(event.target);
    document.querySelector('.drop-target')?.classList.remove('drop-target');
    if (dragged !== undefined && target !== undefined && isBranch(target) && target !== dragged) {
      event.preventDefault();
      event.target.closest('.label, .reference').classList.add('drop-target');
    }
  });
  document.addEventListener('drop', (event) => {
    event.preventDefault();
    document.querySelector('.drop-target')?.classList.remove('drop-target');
    Prototype.menuOfDrop(event.clientX, event.clientY, dragged, referenceAt(event.target));
  });

  const isTyping = (target) => target.closest('input, textarea, dialog, .menu') !== null;
  document.addEventListener('keydown', (event) => {
    if (event.key === 'z' && (event.ctrlKey || event.metaKey) && isTyping(event.target) === false) {
      event.preventDefault();
      operations.undo();
    }
    if (event.key === 'Escape' && isTyping(event.target) === false) {
      closeFile();
    }
  });
  find('#undo').addEventListener('click', operations.undo);
  find('#new-branch').addEventListener('click', () => Prototype.askBranch(headId()));
  find('#stash').addEventListener('click', () => (state.files.length === 0 ? Prototype.say('Non ci sono modifiche da mettere da parte') : Prototype.change(operations.stash)));
  find('#go-to-head').addEventListener('click', () => select(headId()));
  find('#toggle-references').addEventListener('click', () => find('.app').classList.toggle('without-references'));
  find('#theme').addEventListener('click', () => {
    const root = document.documentElement;
    const isDark = getComputedStyle(root).colorScheme === 'dark' || (getComputedStyle(root).colorScheme !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches);
    root.style.colorScheme = isDark ? 'light' : 'dark';
    graph.refreshColors();
  });
  for (const button of document.querySelectorAll('[data-later]')) {
    button.addEventListener('click', () => Prototype.say(button.dataset.later));
  }
  Prototype.startScenarios(() => ((view.selected = CHANGES), closeFile(), refresh()));
})();
