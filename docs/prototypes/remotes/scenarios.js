// Che cosa è successo nel remoto mentre lavoravi. Ogni scelta riparte dallo stesso repository inventato.
'use strict';

(() => {
  const { element } = Prototype;
  const { state, add } = Prototype.work;
  const COLLEAGUE = 'Marco Testa';
  const BRANCH = 'feature/drip-schedule';
  const MINUTE = 60_000;

  const SCENARIOS = {
    files: { label: 'hanno inviato 3 commit, anche su file che stai modificando', arriving: ['feat(irrigation): water the seedlings twice a day', 'fix(irrigation): close the valve when the tank is empty', 'docs: describe the zones'] },
    lines: { label: 'hanno cambiato le stesse righe che stai modificando', arriving: ['feat(irrigation): lower the water for basil', 'test(irrigation): cover the night cycle'], conflict: 'work' },
    commits: { label: 'hanno cambiato le stesse righe di un tuo commit', arriving: ['refactor(irrigation): rename the weekly schedule', 'fix(irrigation): keep the order of the zones'], conflict: 'commits' },
    none: { label: 'non hanno inviato nulla', arriving: [] },
    late: { label: 'inviano un commit proprio mentre fai Push', arriving: [], late: 'fix(irrigation): round the litres of each zone' },
    rewritten: { label: 'hanno riscritto la storia del branch', arriving: ['feat(irrigation): describe zones with their own type'], isRewritten: true },
    password: { label: 'hanno inviato 3 commit, ma il server non ti riconosce', arriving: ['feat(irrigation): water the seedlings twice a day', 'fix(irrigation): close the valve when the tank is empty', 'docs: describe the zones'], asks: 'password' },
    offline: { label: 'non lo sai: la rete si interrompe a metà', arriving: [], isOffline: true },
  };

  const initial = { ...state };
  const remoteBranch = () => state.refs.find(({ kind, name }) => kind === 'remote' && name === BRANCH);
  let current = 'files';

  Prototype.scenario = () => SCENARIOS[current];

  /** Aggiunge al branch remoto dei commit di un collega. */
  Prototype.receive = (subjects) => {
    let { target } = remoteBranch();
    subjects.forEach((subject, index) => {
      target = add({ parents: [target], subject, author: COLLEAGUE, time: Date.now() - (subjects.length - index) * 7 * MINUTE }).id;
    });
    state.refs = state.refs.map((ref) => (ref === remoteBranch() ? { ...ref, target } : ref));
  };

  function start(refresh) {
    Object.assign(state, initial);
    const { arriving, isRewritten } = SCENARIOS[current];
    if (isRewritten === true) {
      // Il commit che c'era prima sparisce dal remoto: al suo posto ce n'è un altro.
      const [parent] = Prototype.work.byId().get(remoteBranch().target).parents;
      state.refs = state.refs.map((ref) => (ref === remoteBranch() ? { ...ref, target: parent } : ref));
    }
    Prototype.receive(arriving);
    refresh();
  }

  Prototype.startScenarios = (refresh) => {
    const select = document.querySelector('#scenario');
    select.append(...Object.entries(SCENARIOS).map(([value, { label }]) => element('option', { value }, label)));
    select.addEventListener('change', () => {
      current = select.value;
      Prototype.interrupt();
      start(refresh);
      Prototype.say('Scenario cambiato: si riparte da capo');
    });
    start(refresh);
  };
})();
