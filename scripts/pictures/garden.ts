import type { Service, TestHosting } from '../../e2e/support/hosting.ts';
import { TestRepository } from '../../e2e/support/repository.ts';
import { drawFaces } from './faces.ts';
import { OWN_STEPS, PEOPLE, STEPS, story } from './story.ts';

/** Il repository inventato che si vede nelle immagini: chi cura un orto condiviso, e quando annaffiare. */
export const PROJECT = 'garden/planner';
export const SERVICE: Service = 'github';
/** Chi usa Talea nelle immagini. */
export const VIEWER = 'priya';
/** Branch rimasto solo qui. */
const MERGED = 'fix/frost-dates';

/** Prepara il progetto sul servizio finto, e il repository di chi lo usa. */
export async function prepareGarden(hosting: TestHosting): Promise<TestRepository> {
  const faces = await drawFaces(Object.keys(PEOPLE));
  for (const [login, name] of Object.entries(PEOPLE)) {
    await hosting.addPerson(SERVICE, login, name, faces.get(login));
  }
  const published = new TestRepository('published');
  published.git(['fast-import', '--quiet'], story(STEPS));
  // Già unito: nel remoto non serve più.
  published.git(['branch', '--quiet', '-D', MERGED]);
  await hosting.addProject(SERVICE, PROJECT, published.path);
  await published.remove();
  const request = { project: PROJECT, passed: ['build', 'test'] };
  await hosting.addRequest(SERVICE, {
    ...request,
    number: 12,
    title: 'Swap seeds with the neighbours',
    author: 'priya',
    branch: 'feature/seed-swap',
    asked: ['ines'],
  });
  await hosting.addRequest(SERVICE, {
    ...request,
    number: 14,
    title: 'Drip irrigation for the south bed',
    author: 'tom',
    branch: 'experiment/drip-irrigation',
    asked: [VIEWER],
  });
  return ownRepository(`${hosting.addresses[SERVICE]}/${PROJECT}.git`);
}

function ownRepository(address: string): TestRepository {
  const repository = new TestRepository('garden-planner');
  repository.cloneFrom(address);
  for (const branch of ['feature/watering', 'feature/seed-swap']) {
    repository.git(['branch', '--quiet', '--track', branch, `origin/${branch}`]);
  }
  repository.git(['branch', '--quiet', MERGED, 'v0.2^2']);
  repository.git(['switch', '--quiet', '--detach']);
  repository.git(['fast-import', '--quiet', '--force'], story(OWN_STEPS));
  repository.git(['switch', '--quiet', 'main']);
  repository.write('src/compost.ts', 'export const ready = false;\n');
  repository.write('src/beds.ts', 'export const beds = ["north", "south", "herbs", "berries"];\n');
  repository.write('README.md', '# Garden planner\n\nWhen to water, sow and pick.\n');
  return repository;
}
