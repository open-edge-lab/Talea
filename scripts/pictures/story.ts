/** La storia dell'orto condiviso che si vede nelle immagini: commit, branch e tag inventati. */
export const PEOPLE = {
  ines: 'Inès Dupont',
  marco: 'Marco Bianchi',
  priya: 'Priya Nair',
  tom: 'Tom Becker',
} as const;

type Files = Readonly<Record<string, string>>;

export interface Step {
  /** Nome con cui lo citano gli altri. */
  readonly name: string;
  readonly branch: string;
  readonly by: keyof typeof PEOPLE;
  readonly hoursAgo: number;
  readonly message: string;
  readonly after?: string;
  readonly joins?: string;
  readonly files: Files;
  readonly tag?: string;
}

const BEDS = 'export const beds = ["north", "south", "herbs"];\n';
const FROST = 'export const lastFrost = { north: "04-28", south: "04-12" };\n';
const WATERING = `import { beds } from './beds';

/** Days between one turn and the next. */
const summer = 2;

export function nextTurn(last: Date): Date {
  return after(last, summer);
}
`;
const WATERING_WITH_RAIN = `import { beds } from './beds';
import { lastRain } from './weather';

/** Days between one turn and the next. */
const summer = 3;

export function nextTurn(last: Date): Date {
  const rain = lastRain();
  return after(rain > last ? rain : last, summer);
}
`;
const WEATHER = `/** The garden's own weather station. */
export function lastRain(): Date {
  return readings.findLast((it) => it.rain > 0).day;
}
`;
const CALENDAR = 'export const view = "month";\n';
const SEEDS = 'export const seeds = ["borage", "chard", "basil"];\n';

export const STEPS: readonly Step[] = [
  {
    name: 'start',
    branch: 'main',
    by: 'ines',
    hoursAgo: 430,
    message: 'Start the garden planner',
    files: { 'README.md': '# Garden planner\n' },
  },
  {
    name: 'beds',
    branch: 'main',
    by: 'ines',
    hoursAgo: 410,
    message: 'Describe the flower beds',
    after: 'start',
    files: { 'src/beds.ts': BEDS },
    tag: 'v0.1',
  },
  {
    name: 'turns',
    branch: 'feature/watering',
    by: 'marco',
    hoursAgo: 388,
    message: 'Work out when to water each plant',
    after: 'beds',
    files: { 'src/watering.ts': WATERING },
  },
  {
    name: 'thirsty',
    branch: 'main',
    by: 'ines',
    hoursAgo: 361,
    message: 'Say how thirsty a plant is',
    after: 'beds',
    files: { 'src/plants.ts': 'export type Thirst = "low" | "high";\n' },
  },
  {
    name: 'frost',
    branch: 'fix/frost-dates',
    by: 'tom',
    hoursAgo: 335,
    message: 'Correct the last frost for the north bed',
    after: 'thirsty',
    files: { 'src/frost.ts': FROST },
  },
  {
    name: 'rain',
    branch: 'feature/watering',
    by: 'marco',
    hoursAgo: 310,
    message: 'Count rain as watering',
    after: 'turns',
    files: { 'src/rain.ts': 'export const enough = 4;\n' },
  },
  {
    name: 'fresh',
    branch: 'feature/watering',
    by: 'marco',
    hoursAgo: 286,
    message: 'Merge main into feature/watering',
    after: 'rain',
    joins: 'thirsty',
    files: { 'src/plants.ts': 'export type Thirst = "low" | "high";\n' },
  },
  {
    name: 'frost-joined',
    branch: 'main',
    by: 'ines',
    hoursAgo: 262,
    message: 'Merge the frost dates',
    after: 'thirsty',
    joins: 'frost',
    files: { 'src/frost.ts': FROST },
    tag: 'v0.2',
  },
  {
    name: 'seeds',
    branch: 'feature/seed-swap',
    by: 'priya',
    hoursAgo: 190,
    message: 'List the seeds to swap',
    after: 'frost-joined',
    files: { 'src/seeds.ts': SEEDS },
  },
  {
    name: 'dry-turns',
    branch: 'feature/watering',
    by: 'marco',
    hoursAgo: 121,
    message: `Skip a turn after the rain

A plant that got rain does not need water: the count starts again from the last rainy day.

- summer turns are longer now that the soil is covered
- the forecast comes from the garden's own weather station`,
    after: 'fresh',
    files: { 'src/watering.ts': WATERING_WITH_RAIN, 'src/weather.ts': WEATHER },
  },
  {
    name: 'calendar-joined',
    branch: 'main',
    by: 'ines',
    hoursAgo: 96,
    message: 'Merge the watering calendar',
    after: 'frost-joined',
    joins: 'dry-turns',
    files: {
      'src/watering.ts': WATERING_WITH_RAIN,
      'src/weather.ts': WEATHER,
      'src/rain.ts': 'export const enough = 4;\n',
    },
    tag: 'v1.0',
  },
  {
    name: 'drip',
    branch: 'experiment/drip-irrigation',
    by: 'tom',
    hoursAgo: 71,
    message: 'Try drip irrigation on the south bed',
    after: 'calendar-joined',
    files: { 'src/drip.ts': 'export const litresPerHour = 2;\n' },
  },
  {
    name: 'calendar',
    branch: 'main',
    by: 'ines',
    hoursAgo: 26,
    message: 'Show the calendar by month',
    after: 'calendar-joined',
    files: { 'src/calendar.ts': CALENDAR },
  },
];

/** Ciò che la persona che usa Talea non ha ancora inviato. */
export const OWN_STEPS: readonly Step[] = [
  {
    name: 'neighbours',
    branch: 'feature/seed-swap',
    by: 'priya',
    hoursAgo: 48,
    message: 'Let neighbours ask for seeds',
    after: 'refs/remotes/origin/feature/seed-swap^0',
    files: { 'src/seeds.ts': `${SEEDS}export const wanted = [];\n` },
  },
  {
    name: 'monday',
    branch: 'main',
    by: 'priya',
    hoursAgo: 3,
    message: 'Start the week on Monday',
    after: 'refs/remotes/origin/main^0',
    files: { 'src/calendar.ts': `${CALENDAR}export const firstDay = "monday";\n` },
  },
];

/** La storia come la vuole `git fast-import`: un commit per volta richiederebbe molto di più. */
export function story(steps: readonly Step[]): string {
  const marks = new Map(steps.map((step, index) => [step.name, `:${index + 1}`]));
  const place = (name: string) => marks.get(name) ?? name;
  const parts = steps.flatMap((step) => {
    const seconds = Math.floor(Date.now() / 1000) - step.hoursAgo * 3600;
    const person = `${PEOPLE[step.by]} <${step.by}@example.com> ${seconds} +0100`;
    const commit = [
      `commit refs/heads/${step.branch}`,
      `mark ${place(step.name)}`,
      `author ${person}`,
      `committer ${person}`,
      data(step.message),
      ...(step.after === undefined ? [] : [`from ${place(step.after)}`]),
      ...(step.joins === undefined ? [] : [`merge ${place(step.joins)}`]),
      ...Object.entries(step.files).flatMap(([name, content]) => [
        `M 100644 inline ${name}`,
        data(content),
      ]),
      '',
    ];
    const tag =
      step.tag === undefined ? [] : [`reset refs/tags/${step.tag}`, `from ${place(step.name)}`, ''];
    return [...commit, ...tag];
  });
  return `${parts.join('\n')}\n`;
}

function data(text: string): string {
  return `data ${Buffer.byteLength(text)}\n${text}`;
}
