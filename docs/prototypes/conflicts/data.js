// Tre file in conflitto. Ogni parte dice che cosa c'è da una parte e dall'altra: come le calcola git.
'use strict';

(() => {
  const lines = (text) => (text === '' ? [] : text.replace(/^\n/, '').split('\n'));
  /** Righe uguali dalle due parti. */
  const same = (text) => ({ kind: 'same', ours: lines(text), theirs: lines(text) });
  /** Righe cambiate da una parte sola: git le unisce da sé. */
  const joined = (from, ours, theirs) => ({ kind: 'joined', from, ours: lines(ours), theirs: lines(theirs) });
  /** Righe cambiate da entrambe: decide l'utente. */
  const clash = (ours, theirs) => ({ kind: 'clash', ours: lines(ours), theirs: lines(theirs) });

  Prototype.conflicting = new Map([
    [
      'config/zones.yaml',
      {
        about: 'cambiato da entrambi',
        parts: [
          same(`
zones:
  - id: basil
    area: 24
    valve: north-1`),
          clash(
            `
    litresPerSquareMetre: 3.5
    covered: true`,
            `
    litresPerSquareMetre: 4.5`,
          ),
          same(`
  - id: tomatoes
    area: 60
    valve: north-2`),
          joined('theirs', '    litresPerSquareMetre: 6', '    litresPerSquareMetre: 6.5'),
          same(`
  - id: seedlings
    area: 12
    valve: south-1
    litresPerSquareMetre: 2`),
          clash(
            `
  - id: orchids
    area: 8
    valve: south-2
    litresPerSquareMetre: 1`,
            `
  - id: lettuce
    area: 32
    valve: south-3
    litresPerSquareMetre: 3`,
          ),
          same(`
rain:
  gauge: roof`),
          joined('ours', '  skipAbove: 0.8', '  skipAbove: 0.9'),
          same(`
  readEvery: 10m`),
        ],
      },
    ],
    [
      'src/irrigation/controller.ts',
      {
        about: 'cambiato da entrambi',
        parts: [
          clash(
            `
import { cyclesOf, type RainGauge } from './rain';
import type { Cycle, Zone } from './zones';`,
            `
import type { Clock } from '../clock';
import type { Cycle, Zone } from './zones';`,
          ),
          same(`

/** Opens and closes the valves of one greenhouse. */
export class Controller {
  readonly #zones: readonly Zone[];
`),
          joined('theirs', '', '  readonly #clock: Clock;'),
          clash(
            `
  constructor(zones: readonly Zone[], rain: RainGauge) {
    this.#zones = zones.filter((zone) => zone.isActive);
    this.#rain = rain;`,
            `
  constructor(zones: readonly Zone[], clock: Clock) {
    this.#zones = zones;
    this.#clock = clock;`,
          ),
          same(`
  }

  next(): Cycle | undefined {
    return this.#zones`),
          clash(
            `
      .flatMap((zone) => cyclesOf(zone, this.#rain))
      .find((cycle) => cycle.startsAt > Date.now());`,
            `
      .flatMap((zone) => zone.profile.cycles)
      .find((cycle) => cycle.startsAt > this.#clock.now());`,
          ),
          same(`
  }
}`),
        ],
      },
    ],
    ['src/irrigation/valves.ts', { about: 'eliminato in main', deletedBy: 'theirs', parts: [] }],
  ]);
})();
