import { describe, expect, it } from 'vitest';
import type { Repository } from '../generated/api';
import { startEngine } from '../test-engine';
import { workTree } from '../test-samples';
import { createRepositoryStore } from './repository-store';

describe('repository store', () => {
  it('keeps the current repository until another one is open', async () => {
    const engine = startEngine();
    const store = createRepositoryStore(engine.transport);
    expect(await store.open('/work/first')).toBe(true);
    expect(store.state.getState().current?.repository.name).toBe('first');

    engine.answer('repo.open', () => ({ wrong: 'shape' }) as unknown as Repository);
    expect(await store.open('/work/second')).toBe(false);
    const { current, opening } = store.state.getState();
    expect(current?.repository.name).toBe('first');
    expect(opening).toMatchObject({ kind: 'failed', failure: { kind: 'unexpected_answer' } });
  });

  it('ignores the answer of a request that was replaced', async () => {
    const engine = startEngine();
    const answers = new Map<string, () => void>();
    engine.answer(
      'repo.open',
      ({ path }) =>
        new Promise((resolve) => {
          answers.set(path, () => resolve(workTree(path)));
        }),
    );
    const store = createRepositoryStore(engine.transport);

    const first = store.open('/work/first');
    const second = store.open('/work/second');
    answers.get('/work/second')?.();
    expect(await second).toBe(true);
    answers.get('/work/first')?.();
    expect(await first).toBe(false);

    expect(store.state.getState().current?.repository.name).toBe('second');
  });
});
