import { TestRepository } from '../../e2e/support/repository.ts';

/** Le zone da annaffiare. Le due versioni cambiano le stesse righe in due punti, e altre ognuna per conto suo. */
function zones(own: {
  readonly basil: string;
  readonly tomatoes: string;
  readonly added: string;
  readonly rain: string;
}): string {
  return `zones:
  - id: basil
    area: 24
    valve: north-1
${own.basil}
  - id: tomatoes
    area: 60
    valve: north-2
    litresPerSquareMetre: ${own.tomatoes}
${own.added}
rain:
  gauge: roof
  skipAbove: ${own.rain}
  readEvery: 10m
`;
}

function schedule(summer: string): string {
  return `import { readGauge } from './rain';
import type { Zone } from './zones';

/** Litres a zone needs today. */
export function litresFor(zone: Zone): number {
  const need = zone.area * zone.litresPerSquareMetre;
${summer}
}
`;
}

/** Un'unione ferma su due file, in una copia tutta sua dell'orto condiviso. */
export function prepareConflict(): TestRepository {
  const garden = new TestRepository('garden-planner');
  const write = (own: Parameters<typeof zones>[0], summer: string) => {
    garden.write('config/zones.yaml', zones(own));
    garden.write('src/watering.ts', schedule(summer));
  };
  write(
    { basil: '    litresPerSquareMetre: 4\n', tomatoes: '6', added: '', rain: '0.9' },
    '  return Math.max(0, need - readGauge());',
  );
  garden.commit('Water each zone on its own');
  garden.git(['switch', '--quiet', '--create', 'summer-schedule']);
  write(
    {
      basil: '    litresPerSquareMetre: 4.5\n',
      tomatoes: '6.5',
      added: '\n  - id: lettuce\n    area: 32\n    valve: south-3\n',
      rain: '0.9',
    },
    '  // In summer the rain dries up quickly.\n  return Math.max(0, need - readGauge() * 0.8);',
  );
  garden.commit('Water more in summer');
  garden.git(['switch', '--quiet', 'main']);
  write(
    {
      basil: '    litresPerSquareMetre: 3.5\n    covered: true\n',
      tomatoes: '6',
      added: '\n  - id: orchids\n    area: 8\n    valve: south-2\n',
      rain: '0.8',
    },
    '  return Math.max(0, Math.round(need - readGauge()));',
  );
  garden.commit('Cover the basil');
  try {
    garden.git(['merge', '--quiet', '--no-edit', 'summer-schedule']);
  } catch {
    // È ciò che si vuole: `git` si ferma sui conflitti, e risponde con un errore.
    return garden;
  }
  throw new Error('the merge had no conflicts to show');
}
