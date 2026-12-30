// Submodule: l'elenco fra i riferimenti, il dettaglio a destra, l'avviso dopo un clone.
'use strict';

(() => {
  const { element, icon } = Prototype;
  const { state } = Prototype.work;
  const PROJECT = Prototype.repository.name;
  const find = (selector) => document.querySelector(selector);
  const count = (number, one, many) => `${number} ${number === 1 ? one : many}`;
  let opened = null;
  let outside = null;

  const isDifferent = ({ isHere, ahead, behind, isRegistered }) => isHere && (ahead.length > 0 || behind.length > 0 || isRegistered);

  /** Le stesse frecce dei branch: quanti commit in più e in meno rispetto a quello che usa il progetto. */
  const distance = ({ isHere, ahead, behind, files, percent }) =>
    percent !== undefined ? `${percent}%` : isHere === false ? 'da scaricare' : [ahead.length > 0 && `↑${ahead.length}`, behind.length > 0 && `↓${behind.length}`, files > 0 && `${files} file`].filter(Boolean).join(' ');

  // Elenco ------------------------------------------------------------------------------------

  const section = element('details', { class: 'submodules', open: true });
  const list = find('.references').lastElementChild;
  const place = () => {
    // Prima dei remoti, che sono un elenco lungo. Dove non ce ne sono la sezione non c'è.
    const branches = list.querySelector(':scope > [data-kind="local"]');
    if (branches !== null && branches.nextElementSibling !== section) {
      branches.after(section);
    }
  };
  new MutationObserver(place).observe(list, { childList: true });

  const row = (submodule) =>
    element(
      'button',
      { type: 'button', class: submodule.isHere ? 'submodule' : 'submodule is-missing', 'aria-current': String(submodule.name === opened), title: `${submodule.path}, da ${submodule.address}`, onclick: () => open(submodule.name) },
      icon('submodule'),
      element('span', { class: 'name' }, submodule.name),
      element('span', { class: 'distance' }, distance(submodule)),
    );

  function drawList() {
    const create = element('button', { type: 'button', class: 'create', title: 'Aggiungi un submodule', 'aria-label': 'Aggiungi un submodule', onclick: (event) => (event.preventDefault(), Prototype.askAdd()) }, icon('plus', 'small'));
    section.hidden = outside !== null;
    section.replaceChildren(element('summary', {}, icon('chevron', 'small'), 'Submodule', element('span', { class: 'count' }, Prototype.submodules.length), create), ...Prototype.submodules.map(row));
    place();
  }

  // Dettaglio ---------------------------------------------------------------------------------

  const panel = element('aside', { class: 'details submodule-details', 'aria-label': 'Dettaglio del submodule', hidden: true });
  find('.app').append(panel);
  const button = (label, tone, run) => element('button', { type: 'button', class: `button small ${tone}`, onclick: run }, label);

  function story({ name, isHere, ahead, behind, files, isRegistered, isNew }) {
    if (isHere === false) {
      return `La cartella è vuota: ${name} non è ancora stato scaricato.`;
    }
    const mine = files === 0 ? '' : ` ${files === 1 ? 'C’è' : 'Ci sono'} anche ${count(files, 'file modificato', 'file modificati')}, non ancora in un commit.`;
    if (ahead.length > 0 && behind.length > 0) {
      return `Le strade si sono divise: ${PROJECT} usa un commit che qui non c’è, e qui ce ne sono ${ahead.length} tuoi. Apri ${name} per unirli.${mine}`;
    }
    if (ahead.length > 0) {
      return `Qui hai ${count(ahead.length, 'commit', 'commit')} in più. ${PROJECT} non li usa finché non lo decidi tu.${mine}`;
    }
    if (behind.length > 0) {
      return `${PROJECT} usa un commit più recente di quello che c’è nella cartella.${mine}`;
    }
    if (isRegistered) {
      return isNew === true ? 'Aggiunto adesso: entra nel progetto con il prossimo commit.' : `${PROJECT} userà questo commit appena registri il cambio, che è in stage.`;
    }
    return `Nella cartella c’è proprio il commit che usa ${PROJECT}.${mine}`;
  }

  function actions(submodule) {
    const { name, isHere, ahead, behind, percent } = submodule;
    if (isHere === false) {
      return [button(percent === undefined ? 'Scarica…' : `Scarico ${percent}%`, 'strong', Prototype.askDownload)];
    }
    return [
      ahead.length > 0 && behind.length === 0 && button(`Usa questi commit in ${PROJECT}`, 'strong', () => Prototype.useInProject(submodule)),
      behind.length > 0 && ahead.length === 0 && button(`Porta al commit di ${PROJECT}`, 'strong', () => Prototype.bringForward(submodule)),
      button(`Apri ${name}`, ahead.length > 0 && behind.length > 0 ? 'strong' : '', () => enter(submodule)),
      ahead.length > 0 && button(`Torna al commit di ${PROJECT}…`, '', () => Prototype.askGoBack(submodule)),
    ];
  }

  function drawPanel() {
    const submodule = Prototype.submodules.find(({ name }) => name === opened);
    panel.hidden = submodule === undefined || outside !== null;
    if (submodule === undefined) {
      return;
    }
    const { name, path, address } = submodule;
    const more = element('button', { type: 'button', class: 'tool', 'aria-label': 'Altre azioni', title: 'Altre azioni', onclick: () => moreAt(more, submodule) }, icon('more', 'small'));
    panel.replaceChildren(
      element('div', { class: 'request-top' }, element('span', { class: 'distance' }, `Submodule di ${PROJECT}`), more, element('button', { type: 'button', class: 'tool', 'aria-label': 'Chiudi', title: 'Chiudi', onclick: close }, icon('close', 'small'))),
      element('h1', {}, name),
      element('p', { class: 'where hint' }, element('span', { class: 'mono' }, path), ', da ', element('span', { class: 'mono' }, address)),
      element('p', { class: 'body' }, story(submodule)),
      element('div', { class: 'request-actions' }, ...actions(submodule)),
      Prototype.bridgeOf(submodule, PROJECT),
    );
  }

  function moreAt(node, submodule) {
    const { right, bottom } = node.getBoundingClientRect();
    const later = (text) => () => Prototype.say(text);
    Prototype.openMenu(right - 260, bottom + 4, submodule.name, [
      { label: 'Mostra nella cartella', run: later('Nella versione vera si apre la cartella') },
      { label: 'Cambia indirizzo…', detail: 'submodule set-url', run: later('Nella versione vera si cambia come quello di un remoto') },
      null,
      { label: `Togli da ${PROJECT}…`, detail: 'git rm', tone: 'removed', run: () => (close(), Prototype.askRemove(submodule)) },
    ]);
  }

  /** Fra le modifiche locali: un altro commit, non delle righe. */
  Prototype.addSubmoduleChanges = (changes) => {
    const headings = changes.querySelectorAll('.files-heading');
    for (const submodule of outside === null ? Prototype.submodules.filter(isDifferent) : []) {
      const { name, path, ahead, behind, isRegistered, isNew, unsent } = submodule;
      const heading = headings[isRegistered ? 1 : 0];
      const folder = path.slice(0, path.lastIndexOf('/') + 1);
      const told = isNew ? 'nuovo' : isRegistered ? count(unsent ?? 1, 'commit in più', 'commit in più') : [ahead.length > 0 && `${ahead.length} in più`, behind.length > 0 && `${behind.length} in meno`].filter(Boolean).join(', ');
      heading?.after(
        element('div', { class: 'change is-submodule', 'aria-current': 'false' }, element('button', { type: 'button', class: 'file', title: `Submodule: ${path}`, onclick: () => open(name) }, element('span', { class: 'state changed' }, icon('submodule')), element('span', { class: 'path' }, element('span', { class: 'folder' }, folder), path.slice(folder.length))), element('span', { class: 'counts hint' }, told)),
      );
    }
  };

  // Avviso dopo un clone, e dentro un submodule -------------------------------------------------

  const banner = element('div', { class: 'banner', role: 'status', hidden: true });
  find('.center').prepend(banner);
  let isDismissed = false;

  function drawBanner() {
    const missing = Prototype.submodules.filter(({ isHere }) => isHere === false);
    banner.hidden = outside === null && (missing.length === 0 || isDismissed);
    if (outside !== null) {
      banner.replaceChildren(icon('submodule'), element('span', {}, element('strong', {}, opened), `, submodule di ${PROJECT}. Qui lavori come in ogni altro repository.`), element('span', { class: 'spacer' }), element('button', { type: 'button', class: 'button small strong', onclick: leave }, `Torna a ${PROJECT}`));
    } else if (missing.length > 0) {
      banner.replaceChildren(icon('submodule'), element('span', {}, element('strong', {}, missing.length === 1 ? `Manca ${missing[0].name}. ` : `Mancano ${missing.length} submodule. `), 'Le loro cartelle sono vuote.'), element('span', { class: 'spacer' }), element('button', { type: 'button', class: 'button small', onclick: () => ((isDismissed = true), drawBanner()) }, 'Lascia così'), element('button', { type: 'button', class: 'button small strong', onclick: Prototype.askDownload }, 'Scarica…'));
    }
  }

  /** Un submodule si apre come un repository qualsiasi: qui se ne mostra la storia. */
  function enter({ name, ahead, behind, base }) {
    const mine = [...ahead, base];
    const long = ({ id }) => id.padEnd(40, id);
    const commits = [...ahead, ...behind, base].map((commit) => {
      const line = ahead.includes(commit) || commit === base ? mine : [...behind, base];
      const parent = line[line.indexOf(commit) + 1];
      return { ...commit, id: long(commit), parents: parent === undefined ? [] : [long(parent)], body: '', kind: 'commit' };
    });
    outside = { ...state };
    opened = name;
    const remote = { kind: 'remote', remote: 'origin', name: 'main', target: long(behind[0] ?? base) };
    Object.assign(state, { commits, refs: [remote], head: null, detached: long(mine[0]), files: [], paused: null });
    find('#repository strong').textContent = `${PROJECT} / ${name}`;
    draw();
  }

  function leave() {
    Object.assign(state, outside);
    outside = null;
    find('#repository strong').textContent = PROJECT;
    draw();
  }

  // -----------------------------------------------------------------------------------------------

  function draw() {
    drawList();
    drawPanel();
    drawBanner();
    Prototype.refresh();
  }
  Prototype.redrawSubmodules = draw;

  function open(name) {
    opened = name;
    draw();
    panel.scrollTop = 0;
  }
  function close() {
    opened = null;
    draw();
  }

  document.addEventListener('click', (event) => {
    if (event.isTrusted && outside === null && opened !== null && event.target.closest('.rows, .references [data-kind], .request, #go-to-head') !== null) {
      close();
    }
  });
  document.addEventListener('keydown', (event) => event.key === 'Escape' && document.querySelector('dialog, .menu') === null && opened !== null && outside === null && close());

  const scenarios = find('#submodule-scenario');
  scenarios.append(...Object.entries(Prototype.submoduleScenarios).map(([value, { label }]) => element('option', { value }, label)));
  const start = () => {
    if (outside !== null) {
      leave();
    }
    const { submodules, arriving, news } = Prototype.submoduleScenarios[scenarios.value];
    // Si riparte anche dal progetto: senza novità, e poi con quelle dello scenario.
    find('#scenario').value = 'none';
    find('#scenario').dispatchEvent(new Event('change'));
    find('.toast').hidden = true;
    Object.assign(Prototype, { submodules: submodules(), submoduleNews: news });
    Prototype.receive(arriving ?? []);
    [opened, isDismissed] = [scenarios.value === 'mine' ? 'protocol' : null, false];
    draw();
  };
  scenarios.addEventListener('change', start);
  start();
})();
