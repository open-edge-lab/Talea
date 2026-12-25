import { describe, expect, it, vi } from 'vitest';
import type { HistoryRow, HistoryRows } from '../generated/api';
import { type RawAnswer, transportOver } from '../transport/transport';
import { createHistoryStore, rowAt } from './history-store';

function rows(from: number, count: number): readonly HistoryRow[] {
  return Array.from({ length: count }, (_, index) => ({
    id: String(from + index).padStart(40, '0'),
    kind: 'commit' as const,
    subject: `Commit ${from + index}`,
    author: 'Someone',
    committedAt: 0,
    lane: 0,
    color: 0,
    edges: [],
  }));
}

interface Engine {
  total: number;
  isComplete: boolean;
  revision: number;
  /** Prima riga di ogni richiesta di righe ricevuta. */
  readonly asked: number[];
}

/** Motore finto con una storia che il test può cambiare. */
function startEngine(total: number) {
  const engine: Engine = { total, isComplete: true, revision: 1, asked: [] };
  const transport = transportOver(async (_, input): Promise<RawAnswer> => {
    const { from, count } = input as { from: number; count: number };
    if (count > 0) {
      engine.asked.push(from);
    }
    const content: HistoryRows = {
      revision: engine.revision,
      rowCount: engine.total,
      isComplete: engine.isComplete,
      laneCount: 1,
      headRow: 0,
      rows: rows(from, Math.max(0, Math.min(count, engine.total - from))),
    };
    return { succeeded: true, content };
  });
  return { engine, store: createHistoryStore(transport, 'repository') };
}

describe('history store', () => {
  it('asks only for the pages in view, once', async () => {
    const { engine, store } = startEngine(1000);
    store.need(0, 40);
    store.need(10, 50);
    await vi.waitFor(() => expect(rowAt(store.state.getState(), 50)?.subject).toBe('Commit 50'));
    store.need(390, 430);
    await vi.waitFor(() => expect(rowAt(store.state.getState(), 430)).not.toBeNull());
    expect(engine.asked).toEqual([0, 200, 400]);
    expect(store.state.getState().rowCount).toBe(1000);
  });

  it('grows while the history is still being read', async () => {
    const { engine, store } = startEngine(120);
    engine.isComplete = false;
    store.need(0, 199);
    await vi.waitFor(() => expect(store.state.getState().rowCount).toBe(120));
    expect(rowAt(store.state.getState(), 150)).toBeNull();

    Object.assign(engine, { total: 500, isComplete: true });
    await vi.waitFor(() => expect(rowAt(store.state.getState(), 150)).not.toBeNull());
    expect(store.state.getState()).toMatchObject({ rowCount: 500, isComplete: true });
  });

  it('drops the rows of a history that has changed', async () => {
    const { engine, store } = startEngine(1000);
    store.need(0, 40);
    await vi.waitFor(() => expect(rowAt(store.state.getState(), 0)).not.toBeNull());
    store.need(600, 640);
    await vi.waitFor(() => expect(rowAt(store.state.getState(), 600)).not.toBeNull());

    engine.revision = 2;
    store.reload();
    await vi.waitFor(() => expect(store.state.getState().revision).toBe(2));
    expect(rowAt(store.state.getState(), 0)).toBeNull();
    expect(rowAt(store.state.getState(), 600)).not.toBeNull();
  });

  it('ignores answers to a view that was left', async () => {
    const { store } = startEngine(1000);
    store.need(0, 40);
    store.show({ isolated: 'refs/heads/main' });
    await vi.waitFor(() => expect(store.state.getState().revision).toBe(1));
    expect(store.state.getState().view).toEqual({ isolated: 'refs/heads/main' });
  });
});
