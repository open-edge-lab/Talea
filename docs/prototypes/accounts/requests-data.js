// Richieste di unione inventate. Su GitHub sono pull request, su GitLab merge request.
'use strict';

(() => {
  const { state } = Prototype.work;
  const HOUR = 3_600_000;

  const SERVICES = {
    github: { name: 'GitHub', site: 'github.com', one: 'pull request', many: 'Pull request', sign: '#', checks: 'Controlli', codeAt: 'github.com/login/device' },
    gitlab: { name: 'GitLab', site: 'gitlab.com', one: 'merge request', many: 'Merge request', sign: '!', checks: 'Pipeline', codeAt: 'gitlab.com/oauth/device' },
  };
  let service = null;

  /** Il servizio a cui è collegato l'account, o `null`. */
  Prototype.service = () => (service === null ? null : SERVICES[service]);
  Prototype.SERVICES = SERVICES;
  Prototype.useService = (name) => (service = name);

  const check = (name, result, detail) => ({ name, result, detail });
  const remoteOf = (area) => state.refs.find(({ kind, name }) => kind === 'remote' && name.includes(area))?.name;

  /** Dalla più recente. `reviews`: chi l'ha guardata, e che cosa ne pensa. */
  Prototype.requests = [
    {
      number: 216,
      title: 'feat(alerts): group notifications by greenhouse',
      author: 'Luca Moretti',
      branch: 'feature/mobile-alerts',
      into: 'main',
      time: Date.now() - 2 * HOUR,
      isDraft: false,
      body: 'With more than one greenhouse the phone kept ringing. Messages about the same greenhouse now arrive together, at most every five minutes.\n\nAn open door is still announced right away.',
      checks: [check('build', 'ok', '2 min'), check('test (linux)', 'ok', '4 min'), check('test (windows)', 'ok', '6 min'), check('lint', 'ok', '40 s')],
      reviews: [
        { author: 'Marco Testa', opinion: 'approved' },
        { author: Prototype.ME, opinion: 'asked' },
      ],
      comments: 3,
    },
    {
      number: 213,
      title: 'fix(heating): close the boiler relay on shutdown',
      author: 'Davide Greco',
      branch: 'release/2.4',
      into: 'main',
      time: Date.now() - 50 * HOUR,
      isDraft: false,
      body: 'After a power cut the relay stayed closed until somebody noticed. It now opens before the controller stops.',
      checks: [check('build', 'ok', '2 min'), check('test (linux)', 'ok', '4 min'), check('test (windows)', 'failed', 'relay_opens_on_shutdown'), check('lint', 'ok', '41 s')],
      reviews: [{ author: 'Elena Riva', opinion: 'changes', text: 'The relay must open also when the watchdog restarts the controller.' }],
      comments: 7,
    },
    {
      number: 208,
      title: 'feat(energy): estimate the cost of a cycle',
      author: 'Elena Riva',
      branch: remoteOf('feature/') === 'feature/drip-schedule' ? 'release/2.4' : remoteOf('feature/'),
      into: 'main',
      time: Date.now() - 98 * HOUR,
      isDraft: true,
      body: 'First sketch. The price of energy is still written in the code.',
      checks: [check('build', 'ok', '2 min'), check('test (linux)', 'running'), check('test (windows)', 'running'), check('lint', 'ok', '39 s')],
      reviews: [],
      comments: 0,
    },
  ];

  /** In breve: `failed` se ne basta uno, `running` se qualcuno lavora ancora. */
  Prototype.resultOf = ({ checks }) => ['failed', 'running', 'ok'].find((result) => checks.some((it) => it.result === result)) ?? 'none';

  /** Che cosa impedisce di unirla, o `null`. */
  Prototype.obstacleTo = (request) => {
    const changes = request.reviews.find(({ opinion }) => opinion === 'changes');
    if (request.isDraft) {
      return 'È una bozza: chi l’ha aperta deve prima dire che è pronta.';
    }
    if (changes !== undefined) {
      return `${changes.author} ha chiesto delle modifiche.`;
    }
    return { failed: 'Un controllo non è riuscito.', running: 'I controlli non hanno ancora finito.' }[Prototype.resultOf(request)] ?? null;
  };
})();
