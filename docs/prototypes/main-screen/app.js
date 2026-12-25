// Unisce i pezzi: selezione, ricerca, branch isolati o nascosti, tema e tastiera.
'use strict';

(() => {
  const { repository, element, icon, keyOf } = Prototype;
  const { DAY, now } = Prototype.time;
  const find = (selector) => document.querySelector(selector);
  const CHANGES = 'changes';

  const byId = new Map(repository.commits.map((commit) => [commit.id, commit]));
  const branches = repository.refs.filter(({ kind }) => kind === 'local' || kind === 'remote');
  const head = branches.find(({ kind, name }) => kind === 'local' && name === repository.head);
  head.isCurrent = true;
  const trunk = Prototype.trunkOf(byId, head.target);
  trunk.add(CHANGES);
  const changesRow = { id: CHANGES, parents: [head.target], kind: 'changes', subject: 'Modifiche locali: 4 file', author: '' };

  const state = { selected: head.target, isolated: null, hidden: new Set(), words: [], author: '', days: '', path: '', isOnlyMatches: false, openFile: null, isSideBySide: false };
  let files = [];
  let model = null;

  // Distanza dal branch remoto seguito.
  const distances = new Map();
  for (const local of branches.filter(({ kind }) => kind === 'local')) {
    const upstream = branches.find(({ kind, name }) => kind === 'remote' && name === local.upstream);
    if (upstream !== undefined) {
      const [mine, theirs] = [Prototype.reachable(byId, [local.target]), Prototype.reachable(byId, [upstream.target])];
      const ahead = [...mine].filter((id) => theirs.has(id) === false).length;
      const behind = [...theirs].filter((id) => mine.has(id) === false).length;
      distances.set(keyOf(local), [ahead > 0 && `↑${ahead}`, behind > 0 && `↓${behind}`].filter(Boolean).join(' '));
    }
  }
  find('#head-distance').textContent = distances.get(keyOf(head));

  /** Etichette per commit: un branch uguale in locale e sul server ne ha una sola. */
  const labelsFor = (visibleBranches) => {
    const labels = new Map();
    const shown = [...visibleBranches, ...repository.refs.filter(({ kind }) => kind === 'tag')];
    for (const reference of shown) {
      const list = labels.get(reference.target) ?? [];
      const twin = list.find(({ kind, name }) => kind === 'local' && reference.kind === 'remote' && name === reference.name);
      if (twin !== undefined) {
        twin.isAlsoRemote = true;
      } else {
        list.push({ ...reference });
      }
      labels.set(reference.target, list);
    }
    return labels;
  };

  const graph = Prototype.createGraph({
    viewport: find('.history'),
    onSelect: (id) => select(id),
    onDraw: (duration) => {
      find('#timing').textContent = `${Prototype.number(repository.commits.length)} commit, ultimo disegno in ${duration.toFixed(1).replace('.', ',')} ms`;
    },
  });

  const isFiltering = () => state.words.length > 0 || state.author !== '' || state.days !== '' || state.path !== '';
  const matches = (commit) => {
    const text = `${commit.subject}\n${commit.author}\n${commit.id}`.toLowerCase();
    return (
      state.words.every((word) => text.includes(word)) &&
      (state.author === '' || commit.author === state.author) &&
      (state.days === '' || commit.time > now - Number(state.days) * DAY) &&
      (state.path === '' || Prototype.filesOf(commit).some(([, path]) => path.toLowerCase().startsWith(state.path)))
    );
  };

  function refresh() {
    const isolated = branches.find((branch) => keyOf(branch) === state.isolated);
    const visibleBranches = isolated !== undefined ? [isolated] : branches.filter((branch) => state.hidden.has(keyOf(branch)) === false);
    const isNarrowed = isolated !== undefined || state.hidden.size > 0;
    let commits = repository.commits;
    if (isNarrowed) {
      const kept = Prototype.reachable(byId, visibleBranches.map(({ target }) => target));
      commits = commits.filter(({ id }) => kept.has(id));
    }
    const found = isFiltering() ? new Set(commits.filter(matches).map(({ id }) => id)) : null;
    if (found !== null && state.isOnlyMatches) {
      commits = Prototype.keepOnly(commits, ({ id }) => found.has(id));
    } else if (commits.some(({ id }) => id === head.target)) {
      commits = [changesRow, ...commits];
    }
    model = {
      commits,
      arrangement: Prototype.arrange(commits, trunk),
      labels: labelsFor(visibleBranches),
      matches: state.isOnlyMatches ? null : found,
      found,
      words: state.words,
      head: head.target,
      selected: state.selected,
    };
    graph.show(model);
    showResults(found, isolated);
    references.update(state, new Map(commits.map(({ id }, index) => [id, model.arrangement.nodes[index].color])));
  }

  function showResults(found, isolated) {
    const bar = find('.results');
    const chip = (text, onclick) => element('button', { type: 'button', class: 'tool', onclick }, text, icon('close', 'small'));
    const option = (label, value) => element('button', { type: 'button', 'aria-pressed': String(state.isOnlyMatches === value), onclick: () => update({ isOnlyMatches: value }) }, label);
    bar.hidden = found === null && isolated === undefined && state.hidden.size === 0;
    bar.replaceChildren(
      ...[
        found !== null && element('span', {}, found.size === 0 ? 'Nessun commit trovato' : `${Prototype.number(found.size)} commit trovati`),
        found !== null && found.size > 0 && element('button', { type: 'button', class: 'tool', 'aria-label': 'Risultato precedente', title: 'Risultato precedente', onclick: () => step(-1) }, icon('up')),
        found !== null && found.size > 0 && element('button', { type: 'button', class: 'tool', 'aria-label': 'Risultato successivo', title: 'Risultato successivo', onclick: () => step(1) }, icon('down')),
        found !== null && element('span', { class: 'choice' }, option('Evidenzia', false), option('Mostra solo questi', true)),
        element('span', { class: 'spacer' }),
        isolated !== undefined && chip(`Solo ${isolated.name}`, () => update({ isolated: null })),
        state.hidden.size > 0 && chip(state.hidden.size === 1 ? '1 branch nascosto' : `${state.hidden.size} branch nascosti`, () => update({ hidden: new Set() })),
        found !== null && chip('Azzera ricerca', clearSearch),
      ].filter(Boolean),
    );
  }

  const update = (change) => {
    Object.assign(state, change);
    refresh();
  };

  function clearSearch() {
    find('#search').value = '';
    find('#filters').reset();
    find('#open-filters').classList.remove('active');
    update({ words: [], author: '', days: '', path: '', isOnlyMatches: false });
    graph.reveal(indexOf(state.selected));
  }

  const indexOf = (id) => model.commits.findIndex((commit) => commit.id === id);

  /** Passa al risultato successivo o precedente rispetto alla riga scelta. */
  function step(direction) {
    const count = model.commits.length;
    for (let index = indexOf(state.selected) + direction; index >= 0 && index < count; index += direction) {
      if (model.found.has(model.commits[index].id)) {
        select(model.commits[index].id);
        return;
      }
    }
  }

  function select(id) {
    state.selected = id;
    model.selected = id;
    const index = indexOf(id);
    for (const row of document.querySelectorAll('.rows .row')) {
      const isSelected = row.id === `row-${index}`;
      row.classList.toggle('selected', isSelected);
      row.setAttribute('aria-selected', String(isSelected));
    }
    find('.history').setAttribute('aria-activedescendant', `row-${index}`);
    if (index >= 0) {
      graph.reveal(index);
    }
    showDetails();
  }

  function showDetails() {
    const panel = find('.details');
    const actions = { onOpen: openFile, onGoTo: goTo, onCopy: copy };
    files = state.selected === CHANGES ? Prototype.showChanges(panel, repository.changes, openFile) : Prototype.showCommit(panel, byId.get(state.selected), actions);
  }

  /** Un commit nascosto dai filtri torna visibile quando lo si cerca di proposito. */
  function goTo(id) {
    closeFile();
    if (indexOf(id) < 0) {
      Object.assign(state, { isolated: null, hidden: new Set(), isOnlyMatches: false });
      refresh();
    }
    select(id);
  }

  function openFile(path) {
    state.openFile = path;
    find('.history').hidden = true;
    find('.results').hidden = true;
    const panel = find('.difference');
    panel.hidden = false;
    Prototype.showDifference(panel, path, {
      isSideBySide: state.isSideBySide,
      onChangeView: (isSideBySide) => {
        state.isSideBySide = isSideBySide;
        openFile(path);
      },
      onClose: closeFile,
    });
    for (const file of document.querySelectorAll('.file')) {
      file.setAttribute('aria-current', String(file.dataset.path === path));
    }
    panel.focus();
  }

  function closeFile() {
    if (state.openFile !== null) {
      state.openFile = null;
      find('.difference').hidden = true;
      find('.history').hidden = false;
      document.querySelector('.file[aria-current="true"]')?.setAttribute('aria-current', 'false');
      refresh();
      graph.reveal(indexOf(state.selected));
      find('.history').focus();
    }
  }

  let toastTimer = 0;
  function say(text) {
    const toast = find('.toast');
    toast.textContent = text;
    toast.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast.hidden = true), 2600);
  }

  function copy(text) {
    navigator.clipboard?.writeText(text).then(
      () => say('SHA copiato'),
      () => say('Il browser non permette di copiare da questa pagina'),
    );
  }

  const references = Prototype.createReferences({
    panel: find('.references'),
    references: repository.refs,
    distances,
    actions: {
      goTo,
      isolate: (key) => update({ isolated: state.isolated === key ? null : key }),
      hide: (key) => {
        const hidden = new Set(state.hidden);
        if (hidden.delete(key) === false) {
          hidden.add(key);
        }
        update({ hidden });
      },
    },
  });

  Object.assign(Prototype, { state, update, select, step, goTo, openFile, closeFile, clearSearch, say, graph, indexOf, getModel: () => model, getFiles: () => files, head, CHANGES });
  refresh();
  showDetails();
})();
