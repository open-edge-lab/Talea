// Una pull request grossa e la sua guida: capitoli, osservazioni e risposte. È tutto inventato, errori compresi.
'use strict';

(() => {
  const RULES = 'docs/review.md';

  const BED = `@@ -0,0 +1,9 @@
+/** Part of a zone, and how wet its soil should stay. */
+export interface Bed {
+  readonly id: BedId;
+  readonly zone: ZoneId;
+  /** Water in the soil, as a percentage: below this the bed is watered. */
+  readonly threshold: number;
+  /** Not every bed has a sensor. */
+  readonly sensor: SensorId | null;
+}`;

  const MIGRATION = `@@ -0,0 +1,11 @@
+export const addBeds: Migration = {
+  version: 7,
+  up(database) {
+    database.run(CREATE_BEDS);
+    for (const zone of database.all<ZoneRow>('SELECT * FROM zones')) {
+      const first = { id: \`\${zone.id}-1\`, zone: zone.id, threshold: 30, sensor: null };
+      database.insert('beds', first);
+    }
+    database.run('ALTER TABLE zones DROP COLUMN moisture');
+  },
+};`;

  const DECISION = `@@ -0,0 +1,12 @@
+/** Beds that need water now, the driest first. */
+export function thirsty(beds: readonly Bed[], readings: Readings): readonly Bed[] {
+  return beds
+    .filter((bed) => moistureOf(bed, readings) < bed.threshold)
+    .sort((first, second) => moistureOf(first, readings) - moistureOf(second, readings));
+}
+
+function moistureOf(bed: Bed, readings: Readings): number {
+  const reading = bed.sensor === null ? undefined : readings.latest(bed.sensor);
+  return reading?.value ?? 0;
+}`;

  const SCHEDULE = `@@ -38,9 +38,7 @@ export function startSchedule(clock: Clock, irrigation: Irrigation): void {
-  for (const zone of irrigation.zones) {
-    for (const time of zone.cycles) {
-      clock.at(time, () => irrigation.water(zone, durationOf(zone)));
-    }
-  }
+  clock.every(minutes(15), () => {
+    irrigation.queue.addAll(thirsty(irrigation.beds, irrigation.readings));
+  });
 }`;

  const QUEUE = `@@ -0,0 +1,19 @@
+/** The pump can feed one valve at a time. */
+export class PumpQueue {
+  readonly #waiting: Bed[] = [];
+
+  add(bed: Bed): void {
+    if (!this.#waiting.some(({ id }) => id === bed.id)) {
+      this.#waiting.push(bed);
+    }
+  }
+
+  async run(valves: Valves): Promise<void> {
+    while (this.#waiting.length > 0) {
+      const [bed] = this.#waiting;
+      await valves.open(bed.id);
+      await sleep(durationOf(bed));
+      await valves.close(bed.id);
+      this.#waiting.shift();
+    }
+  }`;

  const CARD = `@@ -0,0 +1,11 @@
+export function BedCard({ bed, moisture }: Props) {
+  const isDry = moisture !== null && moisture < bed.threshold;
+  return (
+    <article className="bed-card">
+      <h3>{bed.id}</h3>
+      <Gauge value={moisture} threshold={bed.threshold} />
+      {isDry && <p>Needs water</p>}
+    </article>
+  );
+}`;

  const TESTS = `@@ -0,0 +1,9 @@
+test('the driest bed comes first', () => {
+  const beds = [bed('basil', 30), bed('mint', 40)];
+  const order = thirsty(beds, given({ basil: 22, mint: 12 }));
+  expect(order.map(({ id }) => id)).toEqual(['mint', 'basil']);
+});
+
+test('a bed that is wet enough waits', () => {
+  expect(thirsty([bed('basil', 30)], given({ basil: 31 }))).toEqual([]);
+});`;

  const RENAMED = `@@ -21,7 +21,7 @@ export function exportSettings(greenhouse: Greenhouse): Settings {
   return {
     name: greenhouse.name,
-    moisture: zone.moisture,
+    moisture: bed.threshold,
     area: zone.area,
   };`;

  const FROST = `@@ -17,7 +17,7 @@ export const RULES: readonly Rule[] = [
   { name: 'door left open', after: minutes(10) },
-  { name: 'frost', below: 3 },
+  { name: 'frost', below: 0 },
   { name: 'pump without water', after: seconds(30) },
 ];`;

  /** `line` è la riga del file nuovo a cui si riferisce. `comment` è ciò che si invia, nella lingua della pull request. */
  const REMARKS = [
    { id: 'thresholds', kind: 'problem', criterion: 'Perdita di dati', path: 'src/storage/migrations/0007-beds.ts', line: 9, text: 'Le soglie scelte finora si perdono. Ogni aiuola nasce con 30, e subito dopo si elimina la colonna con i valori di prima.', comment: 'The thresholds people have already set are lost: every bed starts at 30, then the column is dropped. Could the migration copy zones.moisture into beds.threshold?' },
    { id: 'no-sensor', kind: 'problem', criterion: 'Correttezza', path: 'src/irrigation/decide.ts', line: 10, text: 'Un’aiuola senza sensore, o con il sensore guasto, vale 0: risulta sempre assetata e si irriga a ogni giro.', comment: 'A bed with no sensor, or whose sensor is down, counts as 0% and gets watered at every round. I would skip it here and raise an alert.' },
    { id: 'open-valve', kind: 'doubt', criterion: 'Correttezza', path: 'src/irrigation/pump-queue.ts', line: 15, text: 'Se qualcosa va storto fra l’apertura e la chiusura, la valvola resta aperta e la fila si ferma.', comment: 'If anything throws between open and close, the valve stays open and the queue stops. Should close be in a finally?' },
    { id: 'text-in-code', kind: 'hint', criterion: 'Regole del progetto', path: 'src/ui/greenhouse/bed-card.tsx', line: 7, text: `Il testo è scritto nel codice. La regola 2 di ${RULES} lo vuole fra le traduzioni.`, comment: `Rule 2 in ${RULES}: texts go in the translations.` },
    { id: 'missing-test', kind: 'doubt', criterion: 'Prove', path: 'tests/irrigation/decide.test.ts', line: 9, text: 'Nessuna prova usa un’aiuola senza sensore: è il caso del problema trovato nel capitolo 2.', comment: 'Could we also test a bed without a sensor?' },
  ];

  const file = (state, path, added, removed, difference) => ({ state, path, added, removed, difference });

  const CHAPTERS = [
    {
      title: 'Ogni aiuola ha la sua soglia',
      text: ['Nasce l’aiuola: una parte di una zona, con la sua soglia di umidità e, se c’è, il suo sensore. Prima la soglia stava nella zona, e valeva per tutto ciò che ci cresceva.', 'Una migrazione crea la tabella e mette un’aiuola in ogni zona che esiste già.'],
      checks: ['Le serre già in uso hanno soglie diverse da 30?', 'Dopo la migrazione si può tornare alla versione di prima?'],
      count: 4, added: 214, removed: 12,
      files: [file('A', 'src/beds/bed.ts', 9, 0, BED), file('A', 'src/storage/migrations/0007-beds.ts', 11, 0, MIGRATION)],
      answers: [['Perché serve una tabella nuova?', 'Una zona può avere più aiuole, ognuna con il suo sensore. Con la soglia nella zona non si potrebbe innaffiare il basilico senza innaffiare anche la menta.', 'src/beds/bed.ts:4']],
    },
    {
      title: 'Quando si irriga',
      text: ['Prima decideva l’orologio: ogni zona aveva i suoi orari. Ora ogni 15 minuti si guarda quali aiuole sono sotto la loro soglia, e si comincia dalla più asciutta.'],
      checks: ['Un giro ogni 15 minuti va bene anche d’estate?', 'Qualcuno conta sugli orari fissi, per esempio per la corrente di notte?'],
      count: 3, added: 356, removed: 148,
      files: [file('A', 'src/irrigation/decide.ts', 11, 0, DECISION), file('M', 'src/irrigation/schedule.ts', 3, 5, SCHEDULE)],
      answers: [['Che cosa succedeva prima a una zona senza sensore?', 'Si irrigava ai suoi orari, senza guardare l’umidità. Con questa modifica quegli orari non ci sono più.', 'src/irrigation/schedule.ts:38']],
    },
    {
      title: 'Una pompa, una fila',
      text: ['La pompa regge una valvola alla volta. Le aiuole assetate si mettono in fila, e una che è già in fila non si aggiunge due volte.'],
      checks: ['Quanto dura la fila se sono asciutte tutte?'],
      count: 2, added: 187, removed: 0,
      files: [file('A', 'src/irrigation/pump-queue.ts', 19, 0, QUEUE)],
      answers: [['E se manca la corrente?', 'La fila sta solo in memoria: al riavvio è vuota, e si riempie di nuovo al primo giro. Le valvole si chiudono da sole quando manca la corrente.', 'docs/valves.md:12']],
    },
    {
      title: 'Che cosa vede chi cura la serra',
      text: ['La mappa mostra le aiuole al posto delle zone, con l’umidità e la soglia. Quelle senza sensore non hanno l’indicatore.'],
      checks: ['Un’aiuola senza sensore si distingue da una asciutta?'],
      count: 3, added: 402, removed: 96,
      files: [file('A', 'src/ui/greenhouse/bed-card.tsx', 10, 0, CARD)],
      answers: [],
    },
    {
      title: 'Le prove',
      text: ['Undici prove nuove, sull’ordine, sulla soglia e sulla fila. Quelle degli orari sono state riscritte per il giro ogni 15 minuti.'],
      checks: [],
      count: 2, added: 521, removed: 38,
      files: [file('A', 'tests/irrigation/decide.test.ts', 9, 0, TESTS)],
      answers: [],
    },
    {
      title: 'Lo stesso nome, in 19 file',
      text: ['Qui cambia solo un nome: zone.moisture diventa bed.threshold. Talea ha controllato che ogni riga sia diversa solo per quello, quindi basta un’occhiata a una.'],
      checks: [],
      count: 19, added: 231, removed: 309, isSame: true,
      files: [file('M', 'src/storage/settings.ts', 1, 1, RENAMED)],
      answers: [],
    },
    {
      title: 'Una parte che la guida non nomina',
      text: ['L’ha trovata Talea, che confronta i capitoli con tutte le righe cambiate. Può essere una svista di chi ha scritto la guida, o una modifica che non c’entra con il resto.'],
      checks: ['Che cosa c’entra l’allarme del gelo con l’irrigazione?'],
      count: 1, added: 1, removed: 1, isLeftOver: true,
      files: [file('M', 'src/alerts/rules.ts', 1, 1, FROST)],
      answers: [['Che cosa cambia?', 'L’allarme del gelo ora scatta sotto 0 gradi, non più sotto 3. Né il titolo né la descrizione ne parlano.', 'src/alerts/rules.ts:18']],
    },
  ];

  const request = {
    number: 221,
    title: 'feat(irrigation): water each bed by its own moisture',
    author: 'Elena Riva',
    branch: 'feature/bed-moisture',
    into: 'main',
    time: Date.now() - 5 * 3_600_000,
    isDraft: false,
    body: 'Beds in the same zone need different amounts of water. Each one now has its own threshold, and the pump serves the driest first.\n\nFixed times are gone.',
    checks: ['build', 'test (linux)', 'test (windows)', 'lint'].map((name) => ({ name, result: 'ok' })),
    reviews: [{ author: Prototype.ME, opinion: 'asked' }],
    comments: 0,
    files: CHAPTERS.flatMap(({ files }) => files.map(({ state, path, added, removed }) => [state, path, added, removed])),
    size: { files: 34, added: 1912, removed: 604 },
  };

  Prototype.requests = [request, ...Prototype.requests];

  Prototype.guided = {
    request,
    chapters: CHAPTERS,
    remarks: REMARKS,
    remarksOf: ({ files }) => REMARKS.filter(({ path }) => files.some((it) => it.path === path)),
    /** Sempre questi, nello stesso ordine, per ogni pull request. */
    criteria: ['Correttezza', 'Perdita di dati', 'Sicurezza', 'Prove', 'Compatibilità', 'Regole del progetto'],
    rules: RULES,
    /** Con gli ultimi commit la migrazione copia le soglie: l'osservazione non vale più. */
    later: {
      commits: 2,
      chapters: [0, 1],
      solved: 'thresholds',
      migration: MIGRATION.replace('threshold: 30', 'threshold: zone.moisture'),
    },
  };
})();
