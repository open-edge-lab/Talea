// Modifiche locali inventate. Ogni riga cambiata sa se è in stage: da qui si ricavano i due elenchi e le
// due differenze, come fa git confrontando ultimo commit, stage e cartella di lavoro.
'use strict';

(() => {
  const KINDS = { ' ': 'same', '+': 'plus', '-': 'minus', '~': 'fold' };

  /** `text` ha un segno davanti a ogni riga; `~40` sono 40 righe uguali nascoste. */
  const file = (path, text, { isStaged = false, isNew = false } = {}) => ({
    path,
    isNew,
    rows: text
      .replace(/^\n/, '')
      .split('\n')
      .map((line) => {
        const kind = KINDS[line[0]] ?? 'same';
        return kind === 'fold' ? { kind, count: Number(line.slice(1)) } : { kind, text: line.slice(1), isStaged: kind !== 'same' && isStaged };
      }),
  });

  Prototype.changedFiles = () => [
    file(
      'config/zones.yaml',
      `
 zones:
   - id: basil
     area: 24
     valve: north-1
-    litresPerSquareMetre: 4
+    litresPerSquareMetre: 3.5
+    covered: true
   - id: tomatoes
     area: 60`,
    ),
    file(
      'notes/rain-gauge.md',
      `
+# Rain gauge
+
+The gauge on the roof counts tips of 0.2 mm.
+Empty it after every storm.`,
      { isNew: true },
    ),
    file(
      'src/irrigation/schedule.ts',
      `
~11
 
 /** Cycles of the week, in the order they start. */
-export function weeklySchedule(zones: readonly Zone[]): readonly Cycle[] {
+export function weeklySchedule(zones: readonly Zone[], rain: RainGauge): readonly Cycle[] {
   return zones
-    .flatMap((zone) => zone.profile.cycles)
+    .filter((zone) => zone.isActive)
+    .flatMap((zone) => cyclesOf(zone, rain))
     .sort((first, second) => first.startsAt - second.startsAt);
 }
~14
 function durationOf(zone: Zone): number {
   const litres = zone.area * zone.profile.litresPerSquareMetre;
-  return Math.round(litres / zone.valve.flow);
+  return Math.ceil(litres / zone.valve.litresPerSecond);
 }
 
-export const EMPTY_SCHEDULE: readonly Cycle[] = [];
+// TODO: remove before the commit
+console.log('rain', RAIN_COVERAGE);`,
    ),
    file(
      'src/irrigation/rain.ts',
      `
~6
 export interface RainGauge {
+  /** Litres fallen on a zone since a moment. */
+  litresSince(moment: Date): number;
 }
 
-const COVERAGE = 0.75;
+/** Share of the needed water that makes a cycle useless. */
+export const RAIN_COVERAGE = 0.8;
~22`,
      { isStaged: true },
    ),
  ];

  /**
   * Righe della differenza da un certo lato. Fuori dallo stage si confronta con ciò che è già in stage, e
   * in stage con l'ultimo commit: le modifiche dell'altro lato compaiono come righe uguali, o spariscono.
   */
  Prototype.rowsOf = ({ rows }, side) => {
    let [before, after] = [1, 1];
    return rows.flatMap((row, index) => {
      if (row.kind === 'fold') {
        before += row.count;
        after += row.count;
        return [{ kind: 'fold', count: row.count, index }];
      }
      const isMine = row.isStaged === (side === 'staged');
      const isGone = row.kind === (side === 'staged' ? 'plus' : 'minus');
      if (row.kind !== 'same' && isMine === false && isGone) {
        return [];
      }
      const kind = row.kind === 'same' || isMine === false ? 'same' : row.kind;
      const line = { kind, text: row.text, index };
      if (kind !== 'plus') {
        line.before = before++;
      }
      if (kind !== 'minus') {
        line.after = after++;
      }
      return [line];
    });
  };

  const isChange = ({ kind }) => kind === 'plus' || kind === 'minus';

  /** File con modifiche da un certo lato, con le righe aggiunte e tolte. */
  Prototype.filesOn = (files, side) =>
    files
      .map((entry) => {
        const mine = entry.rows.filter((row) => isChange(row) && row.isStaged === (side === 'staged'));
        const count = (kind) => mine.filter((row) => row.kind === kind).length;
        return { file: entry, path: entry.path, added: count('plus'), removed: count('minus') };
      })
      .filter(({ added, removed }) => added + removed > 0)
      .sort((one, other) => (one.path < other.path ? -1 : 1));

  /** Modifiche del file che si trovano da un certo lato. */
  Prototype.changesOf = ({ rows }, side) => rows.flatMap((row, index) => (isChange(row) && row.isStaged === (side === 'staged') ? [index] : []));

  /** Rende definitive le righe scelte: le aggiunte diventano normali, le tolte spariscono. */
  Prototype.settle = (files, isSettled) =>
    files
      .map((entry) => ({
        ...entry,
        isNew: entry.isNew && entry.rows.some(isSettled) === false,
        rows: entry.rows.flatMap((row) => {
          if (isChange(row) === false || isSettled(row) === false) {
            return [row];
          }
          return row.kind === 'plus' ? [{ ...row, kind: 'same', isStaged: false }] : [];
        }),
      }))
      .filter(({ rows }) => rows.some(isChange));

  /** Scarta le righe scelte: le aggiunte spariscono, le tolte tornano. */
  Prototype.discardRows = (files, path, indexes) =>
    files
      .map((entry) =>
        entry.path !== path
          ? entry
          : {
              ...entry,
              rows: entry.rows.flatMap((row, index) => {
                if (indexes.has(index) === false) {
                  return [row];
                }
                return row.kind === 'plus' ? [] : [{ ...row, kind: 'same', isStaged: false }];
              }),
            },
      )
      .filter(({ rows }) => rows.some(isChange));
})();
