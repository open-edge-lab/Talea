// Repository inventato, uguale a ogni apertura: le prime righe sono scritte a mano, il resto è
// generato per arrivare a 13.600 commit.
'use strict';
globalThis.Prototype = {};

(() => {
  const MINUTE = 60_000;
  const HOUR = 60 * MINUTE;
  const DAY = 24 * HOUR;
  const TOTAL_COMMITS = 13_600;
  const now = Date.now();

  let seed = 20261225;
  const random = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let mixed = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
  const pick = (items) => items[Math.floor(random() * items.length)];
  const newId = () => Array.from({ length: 40 }, () => '0123456789abcdef'[Math.floor(random() * 16)]).join('');

  const AUTHORS = ['Giulia Ferri', 'Marco Testa', 'Sara Conti', 'Luca Moretti', 'Elena Riva', 'Davide Greco', 'Nadia Costa', 'Tom Becker'];
  const WORK = {
    irrigation: ['pause the pump when the tank is low', 'round valve times to whole seconds', 'read zone profiles from the settings', 'skip a cycle after heavy rain', 'measure the flow of each line', 'warn when a valve stays open'],
    heating: ['smooth the temperature readings', 'keep the night setpoint after a restart', 'share the boiler between two greenhouses', 'close the relay on shutdown', 'learn the warm-up time'],
    ventilation: ['open the roof in small steps', 'limit the motor speed in strong wind', 'read wind speed from the weather station', 'close the vents before spraying'],
    sensors: ['drop readings older than one minute', 'support the new soil probe', 'store the calibration with the sensor', 'retry a failed reading twice', 'name sensors after their bench'],
    alerts: ['group messages by greenhouse', 'mute an alert until tomorrow', 'send a message when a door stays open', 'explain how to fix each alert'],
    energy: ['export the monthly report', 'compare two greenhouses', 'estimate the cost of a cycle', 'round values to one decimal'],
    ui: ['keep the selected greenhouse after a reload', 'show the last reading on the map', 'make the charts readable in sunlight', 'add keyboard shortcuts to the calendar'],
    storage: ['compact readings older than a year', 'write settings atomically', 'move backups out of the data folder', 'speed up the daily summary'],
  };
  const KINDS = ['feat', 'feat', 'fix', 'fix', 'refactor', 'test', 'perf', 'docs'];

  const describe = (area) => `${pick(KINDS)}(${area}): ${pick(WORK[area])}`;
  const commit = (fields) => ({ id: newId(), parents: [], body: '', kind: 'commit', author: pick(AUTHORS), ...fields });

  /** Storia passata: branch che nascono dal principale, crescono e vi rientrano. */
  function growHistory(count, endsAt) {
    const oldestFirst = [];
    const tags = [];
    const leftBehind = [];
    let time = endsAt - count * 2.9 * HOUR;
    const add = (fields) => {
      time += (0.3 + random() * 5.2) * HOUR;
      const created = commit({ time, ...fields });
      oldestFirst.push(created);
      return created.id;
    };
    let main = add({ subject: 'chore: first commit' });
    let open = [];
    let release = 0;
    while (oldestFirst.length < count) {
      const finished = open.find((branch) => branch.left === 0);
      const roll = random();
      if (oldestFirst.length > release * 640 + 420) {
        const version = `v${1 + Math.floor(release / 9)}.${release % 9}.0`;
        main = add({ parents: [main], subject: `release: ${version.slice(1)}` });
        tags.push({ name: version, target: main });
        release += 1;
      } else if (finished !== undefined && roll < 0.55) {
        open = open.filter((branch) => branch !== finished);
        if (random() < 0.004) {
          leftBehind.push({ name: finished.name, target: finished.tip });
        } else {
          main = add({ parents: [main, finished.tip], subject: `Merge branch '${finished.name}'` });
        }
      } else if (open.length < 4 && roll < 0.7) {
        const area = pick(Object.keys(WORK));
        const name = `${pick(['feature', 'fix'])}/${area}-${100 + Math.floor(random() * 900)}`;
        open.push({ name, area, tip: add({ parents: [main], subject: describe(area) }), left: Math.floor(random() * 5) });
      } else if (open.length > 0 && roll < 0.95) {
        const branch = pick(open);
        branch.tip = add({ parents: [branch.tip], subject: describe(branch.area) });
        branch.left = Math.max(0, branch.left - 1);
      } else {
        main = add({ parents: [main], subject: describe(pick(Object.keys(WORK))) });
      }
    }
    return { newestFirst: oldestFirst.reverse(), main, tags, leftBehind };
  }

  /** Ultimi giorni, scritti a mano: [nome, ore fa, genitori, autore, messaggio, corpo]. */
  const RECENT = [
    ['drip1', 0.2, ['drip2'], 'Giulia Ferri', 'feat(irrigation): let each zone skip a cycle after rain', 'The rain gauge already knows how much water fell on each side of the\ngreenhouse. A zone now skips its next cycle when the rain covered at\nleast 80% of what it needs.\n\nZones under the roof ignore the gauge.'],
    ['main1', 0.7, ['main2', 'ph1'], 'Marco Testa', "Merge branch 'fix/ph-sensor-drift'"],
    ['ph1', 1, ['ph2'], 'Sara Conti', 'fix(sensors): recalibrate pH probes after a power loss'],
    ['drip2', 1.4, ['drip3'], 'Giulia Ferri', 'feat(irrigation): build the weekly schedule from zone profiles'],
    ['push1', 2.1, ['push2'], 'Luca Moretti', 'feat(alerts): group notifications by greenhouse'],
    ['main2', 3, ['main3'], 'Elena Riva', 'chore: update the firmware images used by the tests'],
    ['ph2', 3.7, ['main3'], 'Sara Conti', 'test(sensors): reproduce the drift with recorded samples'],
    ['stash', 5, ['drip3'], 'Giulia Ferri', 'Prova con una griglia da 10 minuti'],
    ['drip3', 6.2, ['drip4'], 'Giulia Ferri', 'refactor(irrigation): move valve timing out of the controller'],
    ['push2', 22, ['push3'], 'Luca Moretti', 'feat(alerts): send a push message when a door stays open'],
    ['main3', 23, ['main4', 'vent1'], 'Marco Testa', "Merge branch 'feature/vent-curves'"],
    ['vent1', 25, ['vent2'], 'Nadia Costa', 'feat(ventilation): draw opening curves per season'],
    ['drip4', 26, ['main4'], 'Giulia Ferri', 'feat(irrigation): describe zones in the settings file'],
    ['vent2', 28, ['vent3'], 'Nadia Costa', 'feat(ventilation): limit the motor speed in strong wind'],
    ['push3', 30, ['main5'], 'Luca Moretti', 'refactor(alerts): separate rules from delivery'],
    ['main4', 31, ['main5'], 'Tom Becker', 'docs: explain how to add a new sensor type'],
    ['vent3', 47, ['main6'], 'Nadia Costa', 'feat(ventilation): read wind speed from the weather station'],
    ['main5', 50, ['main6'], 'Marco Testa', 'release: 2.5.0 beta 1'],
    ['old1', 53, ['old2'], 'Davide Greco', 'fix(heating): close the boiler relay on shutdown'],
    ['main6', 72, ['main7', 'cost1'], 'Marco Testa', "Merge branch 'feature/energy-report'"],
    ['cost1', 75, ['cost2'], 'Elena Riva', 'feat(energy): export the monthly report as CSV'],
    ['main7', 78, ['main8'], 'Tom Becker', 'fix(ui): keep the selected greenhouse after a reload'],
    ['cost2', 97, ['main8'], 'Elena Riva', 'feat(energy): compare consumption between greenhouses'],
    ['old2', 100, ['main9'], 'Davide Greco', 'fix(heating): ignore readings older than one minute'],
    ['led1', 121, ['main9'], 'Giulia Ferri', 'experiment: shift the LED spectrum during flowering'],
    ['main8', 124, ['main9'], 'Marco Testa', 'perf(storage): compact readings older than a year'],
    ['main9', 146, ['past'], 'Marco Testa', 'release: 2.4.0'],
  ];

  const past = growHistory(TOTAL_COMMITS - RECENT.length, now - 170 * HOUR);
  const ids = { past: past.main };
  for (const [name] of RECENT) {
    ids[name] = newId();
  }
  const recent = RECENT.map(([name, hours, parents, author, subject, body = '']) =>
    commit({ id: ids[name], time: now - hours * HOUR, parents: parents.map((parent) => ids[parent]), author, subject, body, kind: name === 'stash' ? 'stash' : 'commit' }),
  );

  const local = (name, target, upstream) => ({ kind: 'local', name, target: ids[target], upstream });
  const remote = (name, target) => ({ kind: 'remote', remote: 'origin', name, target });
  Prototype.repository = {
    name: 'serra',
    commits: [...recent, ...past.newestFirst],
    head: 'feature/drip-schedule',
    refs: [
      local('feature/drip-schedule', 'drip1', 'feature/drip-schedule'),
      local('feature/mobile-alerts', 'push1', 'feature/mobile-alerts'),
      local('main', 'main3', 'main'),
      local('experiment/led-spectrum', 'led1', null),
      remote('feature/drip-schedule', ids.drip3),
      remote('feature/mobile-alerts', ids.push1),
      remote('fix/ph-sensor-drift', ids.ph1),
      remote('main', ids.main1),
      remote('release/2.4', ids.old1),
      ...past.leftBehind.slice(-5).map(({ name, target }) => remote(name, target)),
      { kind: 'tag', name: 'v2.5.0-beta.1', target: ids.main5 },
      { kind: 'tag', name: 'v2.4.1', target: ids.old1 },
      { kind: 'tag', name: 'v2.4.0', target: ids.main9 },
      ...past.tags.reverse().map(({ name, target }) => ({ kind: 'tag', name, target })),
      { kind: 'stash', name: 'Prova con una griglia da 10 minuti', target: ids.stash },
      { kind: 'worktree', name: 'serra', branch: 'feature/drip-schedule', target: ids.drip1 },
      { kind: 'worktree', name: 'serra-2.4', branch: 'release/2.4', target: ids.old1 },
    ],
    changes: {
      staged: [['M', 'src/irrigation/rain.ts', 9, 2]],
      unstaged: [['M', 'src/irrigation/schedule.ts', 14, 6], ['M', 'config/zones.yaml', 3, 1]],
      untracked: [['A', 'notes/rain-gauge.md', 22, 0]],
    },
  };
  Prototype.time = { MINUTE, HOUR, DAY, now };
})();
