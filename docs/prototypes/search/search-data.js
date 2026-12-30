// Contenuto inventato di qualche file, nomi di una volta e ricerche già salvate.
'use strict';

(() => {
  const CONTENT = {
    'src/irrigation/schedule.ts': [
      "import type { RainGauge } from './rain';",
      "import type { Zone } from './zones';",
      '',
      '/** Cycles of the week, in the order they start. */',
      'export function weeklySchedule(zones: readonly Zone[], rain: RainGauge): readonly Cycle[] {',
      '  return zones',
      '    .filter((zone) => zone.isActive)',
      '    .flatMap((zone) => cyclesOf(zone, rain))',
      '    .sort((first, second) => first.startsAt - second.startsAt);',
      '}',
      '',
      'function durationOf(zone: Zone): number {',
      '  const litres = zone.area * zone.profile.litresPerSquareMetre;',
      '  return Math.ceil(litres / zone.valve.litresPerSecond);',
      '}',
    ],
    'src/irrigation/rain.ts': [
      'export interface RainGauge {',
      '  /** Litres fallen on a zone since a moment. */',
      '  litresSince(moment: Date): number;',
      '}',
      '',
      '/** Share of the needed water that makes a cycle useless. */',
      'export const RAIN_COVERAGE = 0.8;',
    ],
    'src/irrigation/valves.ts': [
      '/** Opens a valve for the time a cycle needs, and closes it even if the pump stops. */',
      'export async function openValve(valve: Valve, seconds: number): Promise<void> {',
      '  await valve.open();',
      '  await waitOrStop(seconds, valve.pump);',
      '  await valve.close();',
      '}',
    ],
    'src/heating/boiler.ts': ['export class Boiler {', '  /** The relay stays closed for a minute, or the valve sticks. */', '  readonly restSeconds = 60;', '}'],
    'src/alerts/rules.ts': ["export const VALVE_OPEN_TOO_LONG = rule('valve', { after: 900 });", "export const DOOR_LEFT_OPEN = rule('door', { after: 300 });"],
    'config/zones.yaml': ['zones:', '  - id: basil', '    area: 24', '    valve: north-1', '    litresPerSquareMetre: 3.5', '  - id: tomatoes', '    area: 60', '    valve: north-2'],
    'docs/sensors.md': ['# Sensors', '', 'A reader returns one value and the moment it was measured.', 'The rain gauge counts tips of 0.2 mm.'],
    'tests/irrigation/schedule.test.ts': ["it('skips a cycle after heavy rain', () => {", '  const rain = gauge({ litres: 200 });', '  expect(weeklySchedule([basil], rain)).toHaveLength(1);', '});'],
  };

  Prototype.search = {
    content: CONTENT,
    /** Fino a quando un file aveva un altro nome. */
    formerNames: { 'src/irrigation/schedule.ts': { name: 'src/irrigation/controller.ts', until: Date.now() - 45 * 86_400_000 } },
    versions: ['in questa cartella', 'in main', 'in v2.5.0-beta.1', 'in v2.4.0'],
    saved: [
      { name: 'I miei fix di dicembre', query: { about: 'commits', conditions: [{ kind: 'message', value: 'fix' }, { kind: 'author', value: 'Giulia Ferri' }, { kind: 'since', value: '2026-12-01' }] } },
      { name: 'Chi ha toccato la soglia della pioggia', query: { about: 'commits', conditions: [{ kind: 'change', value: 'RAIN_COVERAGE' }] } },
    ],
    recent: ['valve', 'v2.4'],
  };
})();
