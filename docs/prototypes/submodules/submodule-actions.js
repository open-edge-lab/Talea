// Che cosa si può fare di un submodule, e le domande prima di farlo.
'use strict';

(() => {
  const { element, icon, ask } = Prototype;
  const PROJECT = Prototype.repository.name;
  const count = (number, one, many) => `${number} ${number === 1 ? one : many}`;
  const say = (text, onUndo) => Prototype.say(text, onUndo);
  const find = (name) => Prototype.submodules.find((known) => known.name === name);
  const isUntouched = ({ isHere, ahead, files }) => isHere && ahead.length === 0 && files === 0;
  const changed = () => Prototype.redrawSubmodules();

  const change = (name, changes) => {
    Prototype.changeSubmodule(name, changes);
    changed();
  };
  const { record } = Prototype.work;

  // Scaricare ---------------------------------------------------------------------------------

  const choice = ({ name, path, address, isNewServer }) =>
    element(
      'label',
      { class: 'to-download' },
      element('input', { type: 'checkbox', name: 'names', value: name, checked: true }),
      element('span', {}, element('strong', {}, name), element('span', { class: 'hint' }, ` in ${path}`)),
      element('span', { class: 'mono' }, address),
      isNewServer === true && element('span', { class: 'new-server' }, icon('warning', 'small'), 'Talea non si è mai collegata a questo server'),
    );

  Prototype.askDownload = () => {
    const missing = Prototype.submodules.filter(({ isHere }) => isHere === false);
    ask({
      title: missing.length === 1 ? `Scaricare ${missing[0].name}?` : `Scaricare i submodule di ${PROJECT}?`,
      content: [
        element('p', {}, `Sono altri repository che ${PROJECT} tiene al suo interno. Gli indirizzi li ha scelti chi lo ha preparato.`),
        element('div', { class: 'downloads' }, ...missing.map(choice)),
        element('label', { class: 'check' }, element('input', { type: 'checkbox', checked: true }), `Tienili sempre al commit che usa ${PROJECT}, quando ricevi o cambi branch`),
        element('p', { class: 'hint' }, 'Vale solo per quelli in cui non hai cambiato nulla.'),
      ],
      yes: 'Scarica',
      no: 'Non adesso',
      onYes: (answers) => {
        const names = answers.getAll('names');
        if (names.length === 0) {
          return 'Scegline almeno uno.';
        }
        names.forEach((name, index) => download(name, index * 350, index === names.length - 1 ? names.length : null));
        return undefined;
      },
    });
  };

  function download(name, delay, total) {
    let percent = 0;
    const step = () => {
      percent += 12;
      if (percent < 100) {
        change(name, { percent });
        setTimeout(step, 130);
        return;
      }
      change(name, { percent: undefined, isHere: true });
      if (total !== null) {
        say(count(total, 'submodule scaricato', 'submodule scaricati'));
      }
    };
    setTimeout(step, delay);
  }

  // Spostarsi ---------------------------------------------------------------------------------

  Prototype.useInProject = ({ name, ahead }) =>
    Prototype.change(() =>
      record(`${name} in stage`, `${PROJECT} ora usa i tuoi commit di ${name}: il cambio è in stage`, () => Prototype.changeSubmodule(name, { base: ahead[0], ahead: [], isRegistered: true, unsent: ahead.length })),
    );

  Prototype.bringForward = ({ name, behind }) => record(`spostamento di ${name}`, `${name} è al commit che usa ${PROJECT}`, () => Prototype.changeSubmodule(name, { base: behind[0], behind: [] }));

  /** I commit fatti senza un branch sparirebbero dalla vista: prima di andarsene si dà loro un nome. */
  Prototype.askGoBack = (submodule) => {
    const { name, ahead, branch } = submodule;
    const commits = count(ahead.length, 'commit', 'commit');
    const go = (kept) =>
      record(`ritorno di ${name}`, `${name} è tornato al commit di ${PROJECT}. I tuoi ${commits} sono nel branch ${kept}`, () => Prototype.changeSubmodule(name, { ahead: [], behind: [], base: submodule.behind[0] ?? submodule.base }));
    if (branch !== null) {
      go(branch);
      return;
    }
    ask({
      title: `I tuoi ${commits} non sono in nessun branch`,
      content: [
        element('p', {}, `Li hai fatti in ${name} senza un branch. Tornando al commit che usa ${PROJECT} non li troveresti più: dai loro un nome e restano lì.`),
        element('ul', { class: 'commits' }, ...ahead.map(({ id, subject }) => element('li', {}, element('span', {}, subject), element('span', { class: 'hint mono' }, id)))),
        element('label', { class: 'field' }, 'Nome del branch', element('input', { name: 'branch', value: 'soil-moisture', autocomplete: 'off', spellcheck: 'false' })),
      ],
      yes: 'Crea il branch e torna',
      no: 'Resta qui',
      onYes: (answers) => (/^[^\s~^:?*[\\]+$/.test(answers.get('branch')) ? go(answers.get('branch')) : 'Un branch non può avere questo nome.'),
    });
  };

  // Ricevere e inviare ------------------------------------------------------------------------

  Prototype.hasNews = () => Prototype.submoduleNews !== undefined;
  /** Chi non ha nulla di suo segue il progetto. Gli altri restano dove sono, e si dice quali. */
  Prototype.takeNews = () => {
    const news = Prototype.submoduleNews;
    Prototype.submoduleNews = undefined;
    const names = Object.keys(news);
    const [followed, left] = [names.filter((name) => isUntouched(find(name))), names.filter((name) => isUntouched(find(name)) === false)];
    followed.forEach((name) => Prototype.changeSubmodule(name, { base: news[name][0] }));
    left.forEach((name) => Prototype.changeSubmodule(name, { behind: news[name] }));
    changed();
    say(`1 commit ricevuto. ${followed.join(', ')} è aggiornato; ${left.join(', ')} è rimasto dov’era, perché contiene lavoro tuo`);
  };

  /** Chi riceve il progetto deve poter scaricare anche ciò che usa. */
  document.querySelector('#push .main').addEventListener(
    'click',
    (event) => {
      const missing = Prototype.submodules.find(({ unsent }) => unsent > 0);
      if (missing === undefined || Prototype.isRunning()) {
        return;
      }
      event.stopImmediatePropagation();
      const send = (text) => Prototype.runSteps('push', [{ text, until: 100, isNetwork: true }], () => (change(missing.name, { unsent: 0 }), event.target.closest('button').click()));
      ask({
        title: `Prima va inviato ${missing.name}`,
        content: [
          element('p', {}, `${PROJECT} usa ${count(missing.unsent, 'commit', 'commit')} di ${missing.name} che su ${missing.address} non ci sono ancora. Chi riceve ${PROJECT} non riuscirebbe a scaricarlo.`),
          element('button', { type: 'button', class: 'link', onclick: (inner) => (inner.target.closest('dialog').close(), change(missing.name, { unsent: 0 }), event.target.closest('button').click()) }, `Invia solo ${PROJECT}`),
        ],
        yes: `Invia ${missing.name}, poi ${PROJECT}`,
        no: 'Non inviare',
        onYes: () => send(`Invio ${missing.name}`),
      });
    },
    { capture: true },
  );

  // Aggiungere e togliere ---------------------------------------------------------------------

  Prototype.askAdd = () =>
    ask({
      title: `Aggiungere un submodule a ${PROJECT}?`,
      content: [
        element('p', {}, `Un altro repository, tenuto in una cartella di questo. ${PROJECT} ricorda quale commit usa.`),
        element('label', { class: 'field' }, 'Indirizzo, o nome di un tuo progetto', element('input', { name: 'address', placeholder: 'https://github.com/serra/pumps.git', autocomplete: 'off', spellcheck: 'false' })),
        element('label', { class: 'field' }, 'Cartella', element('input', { name: 'path', placeholder: 'vendor/pumps', autocomplete: 'off', spellcheck: 'false' })),
      ],
      yes: 'Aggiungi',
      no: 'Chiudi',
      onYes: (answers) => {
        const [address, path] = [answers.get('address').trim() || 'https://github.com/serra/pumps.git', answers.get('path').trim() || 'vendor/pumps'];
        const name = path.split('/').at(-1);
        if (find(name) !== undefined) {
          return 'In quella cartella c’è già un submodule.';
        }
        const base = { id: '3c9e0f2', subject: 'keep the speed when the voltage drops', author: 'Tom Becker', time: Date.now() - 9e8 };
        const added = { name, path, address: address.replace(/^https?:\/\/|\.git$/g, ''), isHere: true, ahead: [], behind: [], files: 0, branch: null, isRegistered: true, isNew: true, base };
        record(`${name} aggiunto`, `${name} aggiunto: lo trovi in stage`, () => (Prototype.submodules = [...Prototype.submodules, added]));
        return undefined;
      },
    });

  Prototype.askRemove = ({ name, path }) =>
    ask({
      title: `Togliere ${name} da ${PROJECT}?`,
      content: [element('p', {}, `La cartella ${path} sparisce dal progetto. La sua storia resta fra i dati di git, quindi puoi annullare anche senza rete.`)],
      yes: 'Togli',
      no: 'Tienilo',
      onYes: () => Prototype.change(() => record(`${name} tolto`, `${name} tolto: il cambio è in stage`, () => (Prototype.submodules = Prototype.submodules.filter((known) => known.name !== name)))),
    });
})();
