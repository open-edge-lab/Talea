import { describe, expect, it } from 'vitest';
import type { Draft } from '../conflicts/draft';
import { createDraftActions, type DraftsStore } from '../conflicts/drafts';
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

  it('knows whether closing would lose a draft, in any repository', async () => {
    const engine = startEngine();
    const store = createRepositoryStore(engine.transport);
    const openDraft = async (path: string) => {
      await store.open(path);
      const { drafts } = store.state.getState().current?.store ?? {};
      drafts?.open('a.ts', 's1', []);
      return createDraftActions(drafts as DraftsStore, 'a.ts', 's1');
    };
    const written: Draft = new Map([[0, []]]);
    const first = await openDraft('/work/first');
    expect(store.hasUnsaved.getState()).toBe(false);
    first.change(() => written);
    const second = await openDraft('/work/second');
    second.change(() => written);
    second.undo();
    expect(store.hasUnsaved.getState()).toBe(true);
    // Tornando al primo si ritrova la sua bozza.
    expect((await openDraft('/work/first')).undo()).not.toBeNull();
    expect(store.hasUnsaved.getState()).toBe(false);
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
