import { describe, expect, it } from 'vitest';
import type { Repository } from '../generated/api';
import { cleanStatus, fakeTransport, workTree } from '../test-transport';
import { type RawAnswer, transportOver } from '../transport/transport';
import { createRepositoryStore } from './repository-store';

describe('repository store', () => {
  it('shows the status of the opened repository', async () => {
    const repository = workTree('/work/talea');
    const store = createRepositoryStore(
      fakeTransport({ 'repo.open': repository, 'repo.status': cleanStatus }),
    );

    await store.actions.open('/work/talea');

    expect(store.state.getState()).toEqual({
      kind: 'open',
      repository,
      status: { kind: 'ready', status: cleanStatus },
    });
  });

  it('does not read the status of a bare repository', async () => {
    const bare: Repository = {
      id: '/work/copy.git',
      name: 'copy.git',
      layout: { kind: 'bare', gitDir: '/work/copy.git' },
    };
    const store = createRepositoryStore(fakeTransport({ 'repo.open': bare }));

    await store.actions.open('/work/copy.git');

    expect(store.state.getState()).toMatchObject({ status: { kind: 'not_applicable' } });
  });

  it('ignores the answer of a request that was replaced', async () => {
    const answers: ((answer: RawAnswer) => void)[] = [];
    const store = createRepositoryStore(
      transportOver((name) =>
        name === 'repo.open'
          ? new Promise((resolve) => answers.push(resolve))
          : Promise.resolve({ succeeded: true, content: cleanStatus }),
      ),
    );

    const first = store.actions.open('/work/first');
    const second = store.actions.open('/work/second');
    const [answerFirst, answerSecond] = answers;
    answerSecond?.({ succeeded: true, content: workTree('/work/second') });
    await second;
    answerFirst?.({ succeeded: true, content: workTree('/work/first') });
    await first;

    expect(store.state.getState()).toMatchObject({ repository: { name: 'second' } });
  });
});
