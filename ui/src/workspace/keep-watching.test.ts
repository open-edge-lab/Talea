import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { RepositoryChange } from '../generated/api';
import { startEngine } from '../test-engine';
import type { Failure, Transport } from '../transport/transport';
import { EVERYTHING, keepWatching } from './keep-watching';

function setVisibility(state: DocumentVisibilityState): void {
  vi.spyOn(document, 'visibilityState', 'get').mockReturnValue(state);
  document.dispatchEvent(new Event('visibilitychange'));
}

describe('keeping the screen up to date', () => {
  const refresh = vi.fn<(change: RepositoryChange) => void>();
  let stop = () => {};

  beforeEach(() => {
    vi.useFakeTimers();
    refresh.mockReset();
  });
  afterEach(() => {
    stop();
    vi.useRealTimers();
  });

  it('refreshes what changed, only while the page is visible', () => {
    const engine = startEngine();
    stop = keepWatching(engine.transport, '/work/talea', refresh);
    expect(refresh).not.toHaveBeenCalled();
    engine.announce({ references: true, files: false });
    expect(refresh).toHaveBeenLastCalledWith({ references: true, files: false });

    setVisibility('hidden');
    expect(engine.watchers()).toBe(0);
    setVisibility('visible');
    expect(engine.watchers()).toBe(1);
    // Nel frattempo può essere cambiato qualsiasi cosa.
    expect(refresh).toHaveBeenLastCalledWith(EVERYTHING);

    refresh.mockReset();
    window.dispatchEvent(new Event('focus'));
    expect(refresh).toHaveBeenCalledWith(EVERYTHING);
    stop();
    window.dispatchEvent(new Event('focus'));
    expect(refresh).toHaveBeenCalledOnce();
    expect(engine.watchers()).toBe(0);
  });

  it('tries again when the connection drops, but not when it was refused', async () => {
    const watch = vi.fn<Transport['watch']>();
    const transport = { ...startEngine().transport, watch };
    const dropped: Failure = { kind: 'unreachable', detail: 'connection lost' };
    const error = { code: 'repository_not_watchable', detail: '', requestId: 'a-1' } as const;
    watch.mockResolvedValueOnce(dropped).mockResolvedValueOnce(dropped);
    watch.mockResolvedValue({ kind: 'engine', error });

    stop = keepWatching(transport, '/work/talea', refresh);
    await vi.advanceTimersByTimeAsync(900);
    expect(watch).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(200);
    expect(watch).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(2000);
    expect(watch).toHaveBeenCalledTimes(3);
    await vi.advanceTimersByTimeAsync(120_000);
    expect(watch).toHaveBeenCalledTimes(3);
  });
});
