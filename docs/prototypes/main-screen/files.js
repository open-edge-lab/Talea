// File toccati da un commit e contenuto delle differenze: inventati a partire dal suo SHA.
'use strict';

(() => {
  const FILES = {
    irrigation: ['src/irrigation/schedule.ts', 'src/irrigation/rain.ts', 'src/irrigation/valves.ts', 'config/zones.yaml', 'tests/irrigation/schedule.test.ts'],
    heating: ['src/heating/boiler.ts', 'src/heating/setpoints.ts', 'tests/heating/boiler.test.ts'],
    ventilation: ['src/ventilation/curves.ts', 'src/ventilation/motor.ts', 'tests/ventilation/motor.test.ts'],
    sensors: ['src/sensors/calibration.ts', 'src/sensors/reader.ts', 'tests/sensors/drift.test.ts'],
    alerts: ['src/alerts/rules.ts', 'src/alerts/delivery.ts', 'src/ui/alerts/list.tsx'],
    energy: ['src/energy/report.ts', 'src/ui/energy/chart.tsx'],
    ui: ['src/ui/greenhouse/map.tsx', 'src/ui/state/selection.ts', 'src/ui/styles.css'],
    storage: ['src/storage/readings.ts', 'src/storage/settings.ts'],
    docs: ['README.md', 'docs/sensors.md'],
  };

  const DIFFS = {
    code: `@@ -12,8 +12,13 @@ export interface Cycle {
 
 /** Cycles of the week, in the order they start. */
-export function weeklySchedule(zones: readonly Zone[]): readonly Cycle[] {
+export function weeklySchedule(zones: readonly Zone[], rain: RainGauge): readonly Cycle[] {
   return zones
-    .flatMap((zone) => zone.profile.cycles)
+    .filter((zone) => zone.isActive)
+    .flatMap((zone) => cyclesOf(zone, rain))
     .sort((first, second) => first.startsAt - second.startsAt);
 }
 
+/** Share of the needed water that makes a cycle useless. */
+const RAIN_COVERAGE = 0.8;
+
@@ -31,6 +36,16 @@ function durationOf(zone: Zone): number {
   const litres = zone.area * zone.profile.litresPerSquareMetre;
-  return Math.round(litres / zone.valve.flow);
+  return Math.ceil(litres / zone.valve.litresPerSecond);
 }
 
-export const EMPTY_SCHEDULE: readonly Cycle[] = [];
+function cyclesOf(zone: Zone, rain: RainGauge): readonly Cycle[] {
+  const fallen = zone.isCovered ? 0 : rain.litresSince(zone.lastCycle);
+  const needed = zone.area * zone.profile.litresPerSquareMetre;
+  if (fallen < needed * RAIN_COVERAGE) {
+    return zone.profile.cycles;
+  }
+  log.info('cycle skipped after rain', { zone: zone.id, fallen, needed });
+  return zone.profile.cycles.slice(1);
+}
`,
    settings: `@@ -3,10 +3,12 @@ zones:
   - id: basil
     area: 24
     valve: north-1
-    litresPerSquareMetre: 4
+    litresPerSquareMetre: 3.5
+    covered: true
   - id: tomatoes
     area: 60
     valve: north-2
-    litresPerSquareMetre: 6
+    litresPerSquareMetre: 6.5
+    covered: false
     cycles: [06:30, 19:00]
`,
    prose: `@@ -8,7 +8,9 @@
 ## Adding a sensor
 
-Create a file in \`src/sensors\` and export a reader.
+Create a file in \`src/sensors\` and export a reader. The reader returns one value and the moment
+it was measured; everything else is handled by the gateway.
 
 Readings older than one minute are discarded.
+Calibration is stored with the sensor, not with the greenhouse.
`,
  };

  /** Elenco [stato, percorso, righe aggiunte, righe eliminate]. */
  Prototype.filesOf = (commit) => {
    const area = /\((\w+)\)/.exec(commit.subject)?.[1];
    const digits = [...commit.id].map((digit) => Number.parseInt(digit, 16));
    const known = FILES[area] ?? (commit.parents.length > 1 ? [...FILES.sensors, ...FILES.ventilation] : FILES.docs);
    const count = Math.min(known.length, 1 + (digits[0] % known.length) + (commit.parents.length > 1 ? 2 : 0));
    return known.slice(0, count).map((path, index) => {
      const added = 2 + digits[index + 1] * 4;
      const isNew = digits[index + 8] === 0;
      return [isNew ? 'A' : 'M', path, added, isNew ? 0 : digits[index + 16] * 2];
    });
  };

  Prototype.diffOf = (path) => {
    if (path.endsWith('.yaml')) {
      return DIFFS.settings;
    }
    return path.endsWith('.md') ? DIFFS.prose : DIFFS.code;
  };
})();
