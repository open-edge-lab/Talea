import { afterEach, describe, expect, it, vi } from 'vitest';
import type { RepositoryChange } from '../generated/api';
import { httpTransport } from './http';

/** Risposta che arriva a pezzi, tagliati dove capita. */
function streamed(...parts: readonly string[]): Response {
  const encoder = new TextEncoder();
  const body = new ReadableStream<Uint8Array>({
    start: (controller) => {
      for (const part of parts) {
        controller.enqueue(encoder.encode(part));
      }
      controller.close();
    },
  });
  return new Response(body, { status: 200 });
}

describe('changes over HTTP', () => {
  afterEach(() => vi.unstubAllGlobals());

  async function watch(response: Response) {
    const fetchMock = vi.fn<typeof fetch>().mockResolvedValue(response);
    vi.stubGlobal('fetch', fetchMock);
    const onSessionLost = vi.fn();
    const changes: RepositoryChange[] = [];
    const onStart = vi.fn();
    const failure = await httpTransport('secret', onSessionLost).watch(
      '/work/talea',
      { onStart, onChange: (change) => changes.push(change) },
      new AbortController().signal,
    );
    return { fetchMock, onSessionLost, onStart, changes, failure };
  }

  it('reads one change for each line, wherever the lines are cut', async () => {
    const { fetchMock, changes, onStart } = await watch(
      streamed('\n{"references":true,', '"files":false}\n\n{"references":false,"files":true}\n'),
    );
    expect(onStart).toHaveBeenCalledOnce();
    expect(changes).toEqual([
      { references: true, files: false },
      { references: false, files: true },
    ]);
    const [path, request] = fetchMock.mock.calls[0] ?? [];
    expect(path).toBe('/api/watch');
    expect(new Headers(request?.headers).get('Authorization')).toBe('Bearer secret');
  });

  it('notices that the session is over', async () => {
    const error = { code: 'session_required', detail: 'unknown token', requestId: 'a-1' };
    const { onSessionLost, onStart, failure } = await watch(
      new Response(JSON.stringify(error), { status: 401 }),
    );
    expect(onSessionLost).toHaveBeenCalledOnce();
    expect(onStart).not.toHaveBeenCalled();
    expect(failure).toEqual({ kind: 'engine', error });
  });
});
