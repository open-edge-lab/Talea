import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { createStore } from 'zustand/vanilla';
import { type ChangesState, INITIAL_CHANGES } from './changes-state';
import { createProgress } from './progress';

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

const lasting = (duration: number) => () =>
  new Promise<void>((done) => {
    setTimeout(done, duration);
  });

it('announces a slow change until its result is visible', async () => {
  const changes = createStore<ChangesState>(() => INITIAL_CHANGES);
  const isBusy = () => changes.getState().isBusy;
  const showProgress = createProgress(changes);
  void showProgress(lasting(1000)).then(() => showProgress(lasting(1000)));
  await vi.advanceTimersByTimeAsync(600);
  expect(isBusy()).toBe(false);
  await vi.advanceTimersByTimeAsync(200);
  expect(isBusy()).toBe(true);
  // Fra la modifica e la rilettura l'avviso non sparisce mai.
  const seen: boolean[] = [];
  changes.subscribe((state) => seen.push(state.isBusy));
  await vi.advanceTimersByTimeAsync(1100);
  expect(seen).toEqual([]);
  await vi.advanceTimersByTimeAsync(200);
  expect(seen).toEqual([false]);
});

it('says nothing about quick changes, even one after the other', async () => {
  const changes = createStore<ChangesState>(() => INITIAL_CHANGES);
  const showProgress = createProgress(changes);
  const seen: boolean[] = [];
  changes.subscribe((state) => seen.push(state.isBusy));
  for (let count = 0; count < 5; count += 1) {
    void showProgress(lasting(300));
    await vi.advanceTimersByTimeAsync(400);
  }
  expect(seen).not.toContain(true);
});
