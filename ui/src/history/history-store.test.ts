import { describe, expect, it, vi } from 'vitest';
import type { HistoryRow } from '../generated/api';
import { startEngine } from '../test-engine';
import { historyRow } from '../test-samples';
import { createHistoryStore, isReading, rowAt } from './history-store';

/** Righe il cui commit ha per nome la propria posizione iniziale; quelle aggiunte sopra ne hanno una negativa. */
function numbered(from: number, count: number): readonly HistoryRow[] {
  return Array.from({ length: count }, (_, index) => ({
    ...historyRow('a', `Commit ${from + index}`),
    id: String(from + index),
  }));
}

interface Changing {
  total: number;
  isComplete: boolean;
  revision: number;
  /** Commit comparsi in cima dopo l'inizio. */
  added: number;
  /** Prima riga di ogni richiesta di righe ricevuta. */
  readonly asked: number[];
}

/** Motore finto con una storia che il test può cambiare. */
function startHistory(total: number) {
  const engine = startEngine();
  const history: Changing = { total, isComplete: true, revision: 1, added: 0, asked: [] };
  engine.answer('history.rows', ({ from, count }) => {
    if (count > 0) {
      history.asked.push(from);
    }
    const { total: rowCount, isComplete, revision, added } = history;
    const rows = numbered(from - added, Math.max(0, Math.min(count, rowCount - from)));
    return { revision, rowCount, isComplete, laneCount: 1, headRow: 0, rows };
  });
  engine.answer('history.locate', ({ commit }) => ({
    revision: history.revision,
    row: Number(commit) + history.added,
  }));
  return { engine, history, store: createHistoryStore(engine.transport, 'repository') };
}

describe('history store', () => {
  it('asks only for the pages in view, once', async () => {
    const { history, store } = startHistory(1000);
    store.need(0, 40);
    store.need(10, 50);
    await vi.waitFor(() => expect(rowAt(store.state.getState(), 50)?.subject).toBe('Commit 50'));
    store.need(390, 430);
    await vi.waitFor(() => expect(rowAt(store.state.getState(), 430)).not.toBeNull());
    expect(history.asked).toEqual([0, 200, 400]);
    expect(store.state.getState().rowCount).toBe(1000);
  });

  it('grows while the history is still being read', async () => {
    const { history, store } = startHistory(120);
    history.isComplete = false;
    store.need(0, 199);
    await vi.waitFor(() => expect(store.state.getState().rowCount).toBe(120));
    expect(rowAt(store.state.getState(), 150)).toBeNull();

    Object.assign(history, { total: 500, isComplete: true });
    await vi.waitFor(() => expect(rowAt(store.state.getState(), 150)).not.toBeNull());
    expect(store.state.getState()).toMatchObject({ rowCount: 500, isComplete: true });
  });

  it('drops the rows of a history that has changed', async () => {
    const { history, store } = startHistory(1000);
    store.need(0, 40);
    await vi.waitFor(() => expect(rowAt(store.state.getState(), 0)).not.toBeNull());
    store.need(600, 640);
    await vi.waitFor(() => expect(rowAt(store.state.getState(), 600)).not.toBeNull());

    history.revision = 2;
    void store.reload();
    await vi.waitFor(() => expect(store.state.getState().revision).toBe(2));
    expect(rowAt(store.state.getState(), 0)).toBeNull();
    expect(rowAt(store.state.getState(), 600)).not.toBeNull();
  });

  it('stops waiting when the reading fails halfway', async () => {
    const { history, store, engine } = startHistory(120);
    history.isComplete = false;
    store.need(0, 40);
    await vi.waitFor(() => expect(store.state.getState().rowCount).toBe(120));
    expect(isReading(store.state.getState())).toBe(true);

    engine.answer('history.rows', () => Promise.reject(new Error('git stopped')));
    await vi.waitFor(() => expect(store.state.getState().failure).not.toBeNull());
    expect(isReading(store.state.getState())).toBe(false);
    expect(rowAt(store.state.getState(), 0)?.subject).toBe('Commit 0');
  });

  it('ignores answers to a view that was left', async () => {
    const { store } = startHistory(1000);
    store.need(0, 40);
    store.show({ isolated: 'refs/heads/main' });
    await vi.waitFor(() => expect(store.state.getState().revision).toBe(1));
    expect(store.state.getState().view).toEqual({ isolated: 'refs/heads/main' });
  });

  it('follows what is on screen when new commits arrive above it', async () => {
    const { history, store } = startHistory(1000);
    store.need(300, 340);
    await vi.waitFor(() => expect(rowAt(store.state.getState(), 340)).not.toBeNull());

    Object.assign(history, { revision: 2, added: 250, total: 1250 });
    await store.reload();
    await vi.waitFor(() => expect(store.state.getState().shift).toEqual({ rows: 250 }));
    expect(rowAt(store.state.getState(), 550)?.subject).toBe('Commit 300');

    // Chi scorre durante la rilettura resta dove è arrivato.
    Object.assign(history, { revision: 3, added: 260, total: 1260 });
    const reloaded = store.reload();
    store.need(560, 600);
    await reloaded;
    await vi.waitFor(() => expect(store.state.getState().shift).toEqual({ rows: 10 }));

    // Una vista diversa ricomincia da capo: non c'è nulla da tenere fermo.
    const { shift } = store.state.getState();
    store.show({ isolated: 'refs/heads/main' });
    await vi.waitFor(() => expect(store.state.getState().revision).toBe(3));
    expect(store.state.getState().shift).toBe(shift);
  });
});
