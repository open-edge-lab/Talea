import { beforeEach, describe, expect, it, vi } from 'vitest';
import { connect } from './session';

function answer(status: number, content: unknown): Response {
  return new Response(JSON.stringify(content), { status });
}

describe('browser session', () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal('fetch', fetchMock);
    window.history.replaceState(null, '', '/');
  });

  it('exchanges the code of the link and removes it from the address', async () => {
    window.history.replaceState(null, '', '/#code=one-time');
    fetchMock.mockResolvedValue(answer(200, { sessionToken: 'secret' }));

    const session = await connect(() => {});

    expect(session).toMatchObject({ kind: 'connected', shell: 'browser' });
    expect(window.location.hash).toBe('');
    const [path, request] = fetchMock.mock.calls[0] ?? [];
    expect(path).toBe('/api/session');
    expect(request?.body).toBe(JSON.stringify({ code: 'one-time' }));
  });

  it('asks for a new link when there is neither a code nor a token', async () => {
    expect(await connect(() => {})).toEqual({ kind: 'signed_out', failure: null });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('explains why a used link does not work', async () => {
    window.history.replaceState(null, '', '/#code=used');
    const error = { code: 'login_code_invalid', detail: 'unknown code', requestId: 'a-1' };
    fetchMock.mockResolvedValue(answer(401, error));

    expect(await connect(() => {})).toEqual({
      kind: 'signed_out',
      failure: { kind: 'engine', error },
    });
  });

  it('sends the token with every call and drops it when it is no longer accepted', async () => {
    sessionStorage.setItem('talea.sessionToken', 'secret');
    const onSessionLost = vi.fn();
    const session = await connect(onSessionLost);
    if (session.kind !== 'connected') {
      throw new Error('expected a connected session');
    }
    const error = { code: 'session_required', detail: 'unknown token', requestId: 'a-2' };
    fetchMock.mockResolvedValue(answer(401, error));

    await session.transport.call('app.info', {});

    const [, request] = fetchMock.mock.calls[0] ?? [];
    expect(new Headers(request?.headers).get('Authorization')).toBe('Bearer secret');
    expect(onSessionLost).toHaveBeenCalledOnce();
    expect(sessionStorage.getItem('talea.sessionToken')).toBeNull();
  });
});
