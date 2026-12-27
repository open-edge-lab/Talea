// Fetch, pull e push su un remoto inventato. Le modifiche locali non salvate sono il caso normale.
'use strict';

(() => {
  const { icon, ask, openMenu } = Prototype;
  const { state, operations, byId, headId, local, record, add, moveHead } = Prototype.work;
  const find = (selector) => document.querySelector(selector);
  const count = (number, one, many) => `${number} ${number === 1 ? one : many}`;
  let isFetchingAlone = true;

  // Quanto è lontano il remoto ----------------------------------------------------------------

  const missing = (known, from, to) => {
    const there = Prototype.reachable(known, [to]);
    return [...Prototype.reachable(known, [from])].filter((id) => there.has(id) === false);
  };
  Prototype.distanceOf = (known, branch, upstream) => ({ ahead: missing(known, branch.target, upstream.target).length, behind: missing(known, upstream.target, branch.target).length });

  const arrived = () => {
    const upstream = Prototype.upstream();
    return upstream === undefined ? [] : missing(byId(), upstream.target, headId());
  };
  const unsent = () => {
    const upstream = Prototype.upstream();
    return upstream === undefined ? [] : missing(byId(), headId(), upstream.target);
  };

  Prototype.showCounts = () => {
    const [toReceive, toSend] = [arrived().length, unsent().length];
    const isNew = state.head !== null && Prototype.upstream() === undefined;
    find('#pull .count').textContent = toReceive === 0 ? '' : toReceive;
    find('#push .count').textContent = toSend === 0 ? '' : toSend;
    find('#pull .main').title = toReceive === 0 ? 'Chiede al remoto se c’è qualcosa di nuovo e lo unisce' : `${count(toReceive, 'commit da ricevere', 'commit da ricevere')} da origin/${state.head}`;
    find('#push .main').title = isNew ? 'Pubblica questo branch' : toSend === 0 ? 'Niente da inviare' : `${count(toSend, 'commit da inviare', 'commit da inviare')} a origin/${state.head}`;
    const isPaused = state.paused !== null;
    for (const button of document.querySelectorAll('.pair .tool')) {
      button.disabled = isPaused;
    }
  };

  // Pull --------------------------------------------------------------------------------------

  const DOWNLOAD = { text: 'Scarico', until: 100, isNetwork: true };
  const asked = (run) => {
    const { asks } = Prototype.scenario();
    if (asks === 'password') {
      Prototype.askCredentials(() => run());
    } else {
      run();
    }
  };

  /** Riceve ciò che c'è di nuovo e lo unisce, senza perdere ciò che non è ancora in un commit. */
  function pull({ isRebasing = false, onDone = () => {} } = {}) {
    if (Prototype.scenario().isOffline === true) {
      Prototype.runSteps('pull', [{ ...DOWNLOAD, until: 36 }], () => Prototype.sayFailure('github.com non risponde. Non è cambiato nulla.', pull));
      return;
    }
    const ids = arrived();
    if (ids.length === 0) {
      Prototype.runSteps('pull', [DOWNLOAD], () => (Prototype.say('Hai già tutto ciò che c’è nel remoto'), onDone()));
      return;
    }
    asked(() => {
      const isWorking = state.files.length > 0;
      Prototype.runSteps(
        'pull',
        [
          DOWNLOAD,
          ...(isWorking ? [{ text: 'Metto da parte le tue modifiche', until: 100 }] : []),
          { text: isRebasing ? 'Sposto i tuoi commit' : `Unisco ${count(ids.length, 'commit', 'commit')}`, until: 100 },
          ...(isWorking && Prototype.scenario().conflict !== 'commits' ? [{ text: 'Rimetto le tue modifiche', until: 100 }] : []),
        ],
        () => (integrate(ids, isRebasing), onDone()),
      );
    });
  }

  function integrate(ids, isRebasing) {
    const { conflict } = Prototype.scenario();
    const upstream = Prototype.upstream();
    const from = `origin/${upstream.name}`;
    const into = state.head;
    const files = state.files;
    const received = `${count(ids.length, 'commit ricevuto', 'commit ricevuti')} da ${from}`;
    const back = files.length === 0 ? '' : `. Le tue modifiche a ${count(files.length, 'file', 'file')} sono al loro posto`;
    if (isRebasing) {
      operations.rebase(upstream);
      Prototype.say(`${received}, i tuoi vengono dopo${back}`, operations.undo);
      return;
    }
    record(`pull da ${from}`, conflict === undefined ? `${received}${back}` : null, () => {
      if (conflict === 'commits') {
        state.paused = {
          heading: `Pull da ${from}`,
          sides: { ours: 'la tua', theirs: 'quella arrivata' },
          from,
          into,
          target: upstream.target,
          parked: files.length === 0 ? null : files,
          conflicts: [
            { path: 'src/irrigation/controller.ts', about: 'cambiato da te e da Marco Testa', choice: null },
            { path: 'src/irrigation/valves.ts', about: 'eliminato da Marco Testa', choice: null },
          ],
        };
        state.files = [];
        return;
      }
      moveHead(add({ parents: [headId(), upstream.target], subject: `Merge branch '${upstream.name}' of github.com:serra/serra` }).id);
      if (conflict === 'work' && files.some(({ path }) => path === 'config/zones.yaml')) {
        const others = files.length - 1;
        state.paused = {
          isAboutWork: true,
          heading: 'Le tue modifiche e quelle arrivate',
          hint: others === 0 ? '' : `Le tue modifiche agli altri ${others} file sono già al loro posto.`,
          sides: { ours: 'le tue', theirs: 'quelle arrivate' },
          from,
          into,
          parked: files,
          conflicts: [{ path: 'config/zones.yaml', about: 'stesse righe cambiate da te e da Marco Testa', choice: null }],
        };
      }
    });
  }

  Prototype.undoPull = () => {
    operations.abandonMerge();
    Prototype.say('Pull annullato: branch e file sono tornati com’erano');
  };

  Prototype.finishWork = () => {
    const { parked, conflicts } = state.paused;
    const dropped = new Set(conflicts.filter(({ choice }) => choice === 'theirs').map(({ path }) => path));
    state.files = parked.filter(({ path }) => dropped.has(path) === false);
    state.paused = null;
    operations.stage('', new Set());
    Prototype.say(`Le tue modifiche a ${count(state.files.length, 'file', 'file')} sono al loro posto`, operations.undo);
  };

  /** Prima di unire si guarda se nel remoto è sparito qualcosa che qui c'è già. */
  function startPull(options = {}) {
    if (Prototype.upstream() === undefined) {
      Prototype.say(state.head === null ? 'Sei su un commit senza branch: qui non c’è nulla da ricevere' : `${state.head} non è ancora nel remoto: pubblicalo con Push`);
      return;
    }
    if (Prototype.scenario().isRewritten !== true || arrived().length === 0) {
      Prototype.change(() => pull(options));
      return;
    }
    const lost = missing(byId(), local(state.head).target, Prototype.upstream().target).filter((id) => byId().get(id).subject.startsWith('refactor(irrigation)'));
    Prototype.runSteps('pull', [DOWNLOAD], () => Prototype.askRewritten(lost, { onRebase: () => Prototype.change(() => integrate(arrived(), true)), onMerge: () => Prototype.change(() => integrate(arrived(), false)) }));
  }

  // Push --------------------------------------------------------------------------------------

  function send(name) {
    const sent = unsent().length;
    Prototype.runSteps('push', [{ text: 'Invio', until: 100, isNetwork: true }], () => {
      const { late } = Prototype.scenario();
      if (late !== undefined && arrived().length === 0 && byId().get(Prototype.upstream()?.target)?.subject !== late) {
        Prototype.receive([late]);
        operations.stage('', new Set());
        Prototype.askPullFirst(arrived(), () => startPull({ onDone: () => send(name) }));
        return;
      }
      const target = headId();
      const known = state.refs.some((ref) => ref.kind === 'remote' && ref.name === name);
      state.refs = known ? state.refs.map((ref) => (ref.kind === 'remote' && ref.name === name ? { ...ref, target } : ref)) : [...state.refs, { kind: 'remote', remote: 'origin', name, target }];
      state.refs = state.refs.map((ref) => (ref === local(state.head) ? { ...ref, upstream: name } : ref));
      operations.stage('', new Set());
      Prototype.say(known ? `${count(sent, 'commit inviato', 'commit inviati')} a origin/${name}` : `${name} pubblicato su origin`);
    });
  }

  function push() {
    if (state.head === null) {
      Prototype.say('Sei su un commit senza branch: creane uno per inviarlo');
    } else if (Prototype.upstream() === undefined) {
      Prototype.askPublish(state.head, (name) => send(name));
    } else if (arrived().length > 0) {
      Prototype.askPullFirst(arrived(), () => startPull({ onDone: () => state.paused === null && send(Prototype.upstream().name) }));
    } else if (unsent().length === 0) {
      Prototype.say('Il remoto ha già tutto');
    } else {
      send(Prototype.upstream().name);
    }
  }

  const overwrite = () => {
    const { name } = Prototype.upstream();
    Prototype.askOverwrite(name, arrived(), () => send(name));
  };

  // Menu --------------------------------------------------------------------------------------

  const below = (node) => {
    const { left, bottom } = node.getBoundingClientRect();
    return [left, bottom + 4];
  };
  find('#pull .main').addEventListener('click', () => Prototype.isRunning() || startPull());
  find('#push .main').addEventListener('click', () => Prototype.isRunning() || Prototype.change(push));
  find('#pull .arrow').addEventListener('click', () => {
    if (Prototype.interrupt()) {
      Prototype.say('Interrotto: non è cambiato nulla');
      return;
    }
    openMenu(...below(find('#pull')), 'Ricevere dal remoto', [
      { label: 'Ricevi e unisci', detail: 'pull', run: () => startPull() },
      { label: 'Ricevi e metti i tuoi commit dopo', detail: 'pull --rebase', run: () => startPull({ isRebasing: true }) },
      { label: 'Scarica senza unire', detail: 'fetch', run: () => Prototype.runSteps('pull', [DOWNLOAD], () => Prototype.say('Scaricato: branch e file non sono cambiati')) },
      null,
      { label: isFetchingAlone ? 'Smetti di controllare ogni 5 minuti' : 'Controlla da solo ogni 5 minuti', detail: 'fetch', run: () => ((isFetchingAlone = !isFetchingAlone), Prototype.say(isFetchingAlone ? 'Talea controlla il remoto ogni 5 minuti, finché la guardi' : 'Il remoto si controlla solo quando lo chiedi')) },
    ]);
  });
  find('#push .arrow').addEventListener('click', () => {
    if (Prototype.interrupt()) {
      Prototype.say('Interrotto: il remoto potrebbe aver già ricevuto i commit');
      return;
    }
    openMenu(...below(find('#push')), 'Inviare al remoto', [
      { label: 'Invia i tuoi commit', detail: 'push', run: () => Prototype.change(push) },
      { label: 'Invia anche i tag', detail: 'push --follow-tags', run: () => Prototype.change(push) },
      null,
      { label: 'Sovrascrivi il branch remoto…', detail: 'push --force-with-lease', tone: 'removed', run: () => (Prototype.upstream() === undefined ? push() : overwrite()) },
    ]);
  });

  /** Il tasto destro offre anche ciò che riguarda il remoto. */
  Prototype.openMenu = (x, y, title, items) => {
    const remote = state.refs.find(({ kind, name }) => kind === 'remote' && title === `origin/${name}`);
    const tag = state.refs.find(({ kind, name }) => kind === 'tag' && title === name);
    const extra = [];
    if (remote !== undefined) {
      const remove = () => {
        state.refs = state.refs.filter((ref) => ref !== remote);
        operations.stage('', new Set());
        Prototype.say(`${remote.name} eliminato da origin`);
      };
      extra.push(null, { label: 'Elimina dal remoto…', detail: 'push --delete', tone: 'removed', run: () => ask({ title: `Eliminare ${remote.name} da origin?`, content: [Prototype.element('p', {}, 'Sparisce per tutti. Il branch locale, se c’è, resta.')], yes: 'Elimina dal remoto', no: 'Tienilo', isDangerous: true, onYes: remove }) });
    } else if (tag !== undefined) {
      extra.push({ label: 'Invia il tag a origin', detail: 'push', run: () => Prototype.runSteps('push', [{ text: 'Invio', until: 100, isNetwork: true }], () => Prototype.say(`Tag ${tag.name} inviato`)) });
    }
    openMenu(x, y, title, [...items, ...extra]);
  };
  Prototype.icon = icon;
})();
