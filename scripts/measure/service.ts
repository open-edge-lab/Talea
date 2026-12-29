import { request } from 'node:https';
import { setTimeout as wait } from 'node:timers/promises';
import { TestService } from '../../e2e/support/service.ts';
import { memoryOfTree } from './memory.ts';
import { median, megabytes, milliseconds, report } from './report.ts';

/** Tempo perché memoria e connessioni si assestino prima di misurare. */
export const SETTLING_MS = 4_000;

/** Peso e tempi del servizio web, chiamato come farebbe il browser. */
export async function measureService(path: string): Promise<void> {
  const started = performance.now();
  const service = await TestService.start([path]);
  report('service start', milliseconds(performance.now() - started));
  try {
    await wait(SETTLING_MS);
    report('service memory after start', megabytes(memoryOfTree(service.pid)));
    const call = await signIn(service);
    const id = textOf(await call('repo.open', { path }), 'id');

    // La storia si legge una volta sola: queste due misure non si possono ripetere.
    const asked = performance.now();
    await call('history.rows', { repository: id, from: 0, count: 200 });
    report('first rows of the history', milliseconds(performance.now() - asked));
    await call('history.authors', { repository: id });
    report('whole history', milliseconds(performance.now() - asked));

    const operations = {
      'repo.open': { path },
      'repo.status': { repository: id },
      'refs.list': { repository: id },
      'history.rows': { repository: id, from: 5000, count: 200 },
      'history.find': { repository: id, query: { text: 'fix' } },
    };
    for (const [name, input] of Object.entries(operations)) {
      report(name, await median(() => call(name, input)));
    }
    await wait(SETTLING_MS);
    report('service memory after use', megabytes(memoryOfTree(service.pid)));
  } finally {
    await service.stop();
  }
}

type Answer = Record<string, unknown>;

async function signIn(service: TestService) {
  const code = new URL(service.signInLink()).hash.replace('#code=', '');
  const token = textOf(await post(service.url, '/api/session', { code }, null), 'sessionToken');
  return (operation: string, input: object) =>
    post(service.url, `/api/operations/${operation}`, input, token);
}

function post(url: string, path: string, body: object, token: string | null): Promise<Answer> {
  return new Promise((done, fail) => {
    const headers = {
      'Content-Type': 'application/json',
      ...(token === null ? {} : { Authorization: `Bearer ${token}` }),
    };
    const options = { method: 'POST', rejectUnauthorized: false, headers };
    const call = request(`${url}${path}`, options, (response) => {
      const chunks: Buffer[] = [];
      response.on('data', (chunk: Buffer) => chunks.push(chunk));
      response.on('end', () => {
        const text = Buffer.concat(chunks).toString('utf8');
        if (response.statusCode === 200) {
          done(JSON.parse(text));
        } else {
          fail(new Error(`${path} answered ${response.statusCode}: ${text}`));
        }
      });
    });
    call.on('error', fail);
    call.end(JSON.stringify(body));
  });
}

function textOf(answer: Answer, field: string): string {
  const value = answer[field];
  if (typeof value !== 'string') {
    throw new Error(`the answer has no ${field}`);
  }
  return value;
}
