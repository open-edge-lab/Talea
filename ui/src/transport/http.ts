import { type RawAnswer, type Result, receive, type Transport, transportOver } from './transport';

/**
 * Collegamento usato dal browser: chiama il servizio locale con il token di sessione.
 *
 * `onSessionLost` viene chiamata quando il servizio non riconosce più il token, per esempio dopo
 * un riavvio.
 */
export function httpTransport(sessionToken: string, onSessionLost: () => void): Transport {
  const authorized = async (path: string, body: unknown, signal: AbortSignal | null) => {
    const headers = { Authorization: `Bearer ${sessionToken}` };
    const response = await post(path, body, headers, signal);
    if (response.status === 401) {
      onSessionLost();
    }
    return response;
  };
  return transportOver({
    send: async (name, input) => answerOf(await authorized(`/api/operations/${name}`, input, null)),
    listen: async (repository, { onStart, onMessage }, signal) => {
      const response = await authorized('/api/watch', { repository }, signal);
      if (response.ok === false || response.body === null) {
        return answerOf(response);
      }
      onStart();
      for await (const line of linesOf(response.body)) {
        onMessage(JSON.parse(line));
      }
      return { succeeded: true, content: null };
    },
  });
}

/** Scambia il codice monouso del link di accesso con un token di sessione. */
export function exchangeLoginCode(code: string): Promise<Result<SessionGrant>> {
  return receive(
    async () => answerOf(await post('/api/session', { code }, {}, null)),
    isSessionGrant,
  );
}

interface SessionGrant {
  readonly sessionToken: string;
}

function isSessionGrant(content: unknown): content is SessionGrant {
  return (
    typeof content === 'object' &&
    content !== null &&
    'sessionToken' in content &&
    typeof content.sessionToken === 'string'
  );
}

function post(
  path: string,
  body: unknown,
  headers: Readonly<Record<string, string>>,
  signal: AbortSignal | null,
): Promise<Response> {
  return fetch(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', ...headers },
    body: JSON.stringify(body),
    signal,
  });
}

async function answerOf(response: Response): Promise<RawAnswer> {
  const content: unknown = await response.json();
  return { succeeded: response.ok, content };
}

/** Righe non vuote di una risposta che arriva a pezzi: quelle vuote dicono solo "sono qui". */
async function* linesOf(body: ReadableStream<Uint8Array>): AsyncGenerator<string> {
  const reader = body.getReader();
  const decoder = new TextDecoder();
  let incomplete = '';
  for (;;) {
    const { done, value } = await reader.read();
    if (done === true) {
      return;
    }
    const lines = (incomplete + decoder.decode(value, { stream: true })).split('\n');
    incomplete = lines.pop() ?? '';
    yield* lines.filter((line) => line !== '');
  }
}
